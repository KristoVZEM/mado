import { resolverPrimero } from './cadena.ts';
import { buscar, catalogo } from './busqueda.ts';
import type { OpcionesCatalogo } from './busqueda.ts';
import { episodio } from './episodio.ts';
import type { DetalleEpisodio } from './episodio.ts';
import { episodios } from './episodios.ts';
import { createHttp } from './http.ts';
import type { Http, HttpOptions } from './http.ts';
import { crearResolverMP4Upload } from './resolver-mp4upload.ts';
import type { CapturarStream } from './resolver-mp4upload.ts';
import { crearResolverZilla } from './zilla.ts';
import type { Idioma, Playable, ResolverServidor } from './types.ts';

export * from './errors.ts';
export * from './anilist/index.ts';
export * from './avisos.ts';
export type { Embed, Idioma, Playable, ResolverServidor } from './types.ts';
export { createHttp } from './http.ts';
export type { Http, HttpConPrioridad, HttpOptions, Prioridad } from './http.ts';
export type { OpcionesCatalogo, OrdenCatalogo, ResultadoBusqueda } from './busqueda.ts';
export type { Episodio, Ficha } from './episodios.ts';
export { crearResolverMP4Upload } from './resolver-mp4upload.ts';
export type { CapturarStream } from './resolver-mp4upload.ts';

export interface OpcionesFuentes {
  /** Cliente ya construido (tests). Si falta, se crea uno con `httpOptions`. */
  http?: Http;
  httpOptions?: HttpOptions;
  /**
   * Carga un embed en un WebView oculto y devuelve la URL del stream (en la app, el comando
   * `resolve_webview`). Sin ella, MP4Upload no entra en la cadena por defecto.
   */
  capturarStream?: CapturarStream;
  /** Cadena de servidores en orden de prioridad. Por defecto: Zilla y MP4Upload (si hay captura). */
  resolvers?: ResolverServidor[];
  /** Reloj en milisegundos (tests). */
  ahora?: () => number;
}

/** Cuánto se recuerda la página de un episodio: elegir servidor o idioma al verlo no la vuelve a pedir. */
const VALIDEZ_EPISODIO_MS = 10 * 60_000;

export function crearFuentes(opts: OpcionesFuentes = {}) {
  const http = opts.http ?? createHttp(opts.httpOptions);
  const resolvers = opts.resolvers ?? [
    crearResolverZilla(http),
    ...(opts.capturarStream ? [crearResolverMP4Upload(opts.capturarStream)] : []),
  ];
  const ahora = opts.ahora ?? Date.now;
  const leidos = new Map<string, { desde: number; detalle: Promise<DetalleEpisodio> }>();
  function leer(slug: string, n: number): Promise<DetalleEpisodio> {
    for (const [k, v] of leidos) if (ahora() - v.desde >= VALIDEZ_EPISODIO_MS) leidos.delete(k);
    const clave = `${slug}/${n}`;
    const detalle = episodio(http, slug, n);
    const entrada = { desde: ahora(), detalle };
    leidos.set(clave, entrada);
    detalle.catch(() => {
      if (leidos.get(clave) === entrada) leidos.delete(clave);
    });
    return detalle;
  }
  function leido(slug: string, n: number): Promise<DetalleEpisodio> | undefined {
    const e = leidos.get(`${slug}/${n}`);
    return e && ahora() - e.desde < VALIDEZ_EPISODIO_MS ? e.detalle : undefined;
  }

  return {
    buscar: (query: string) => buscar(http, query),
    catalogo: (opciones?: OpcionesCatalogo) => catalogo(http, opciones),
    episodios: (slug: string) => episodios(http, slug),
    /** Los `server` de los embeds de ese episodio en ese idioma, sin repetir y en el orden de la página. */
    async servidores(slug: string, n: number, idioma: Idioma = 'SUB'): Promise<string[]> {
      const detalle = await (leido(slug, n) ?? leer(slug, n));
      return [...new Set((detalle.embeds[idioma] ?? []).map((e) => e.server))];
    },
    /**
     * `preferido`: el `servidor` de un Playable anterior, para probarlo primero. `excluidos`: los `servidor` que
     * ya fallaron al reproducir, para no volver a ellos.
     */
    async resolver(
      slug: string,
      n: number,
      idioma: Idioma = 'SUB',
      preferido?: string,
      excluidos: readonly string[] = [],
    ): Promise<Playable> {
      const intentar = async (detalle: DetalleEpisodio): Promise<Playable> => {
        const { playable } = await resolverPrimero(
          detalle.embeds[idioma] ?? [],
          resolvers,
          http.userAgent,
          preferido,
          excluidos,
        );
        return detalle.malId === null ? playable : { ...playable, malId: detalle.malId };
      };
      const previo = leido(slug, n);
      if (!previo) return intentar(await leer(slug, n));
      const detalle = await previo;
      try {
        return await intentar(detalle);
      } catch (e) {
        // La fuente pudo cambiar los enlaces desde que se leyó. Con los mismos, repetir no serviría de nada.
        const nuevo = await leer(slug, n);
        if (JSON.stringify(nuevo.embeds[idioma]) === JSON.stringify(detalle.embeds[idioma])) throw e;
        return intentar(nuevo);
      }
    },
  };
}
export * from './tmdb/index.ts';
export * from './aniskip/index.ts';
