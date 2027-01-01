import { obraPorId, obrasPorMal, type ClienteAnilist, type EntradaLista } from '../../../core/src/index.ts';
import { clienteAnilistFondo } from './anilistCliente.ts';
import { episodiosLeer, importacionDescartar, importacionPendientes, importarSerie } from './datos.ts';
import { fichaVigenteDeCache } from './fichaCache.ts';
import { fuentesFondo } from './fuentes.ts';
import { importarLista, type AvanceImportacion, type ResumenImportacion } from './importarLista.ts';

/**
 * El importador de la lista de AniList en la app: prioridad baja en las dos colas y una sola pasada a la vez. Las fichas que
 * lee no se guardan en `episodios_cache`, para no echar de ahí las de la biblioteca (tope de 500). Las consultas van sin
 * cuenta: no puede escribir en AniList.
 */
export function crearImportador(o: {
  refrescar(): void;
  alAvanzar(a: AvanceImportacion): void;
  cliente?: ClienteAnilist;
}) {
  const cliente = o.cliente ?? clienteAnilistFondo;
  let enCurso: { promesa: Promise<ResumenImportacion | null>; cancelada: boolean } | null = null;

  /** Si ya hay una pasada, devuelve esa. `null` si falla la base. Nunca lanza. */
  function importar(lista: readonly EntradaLista[]): Promise<ResumenImportacion | null> {
    if (enCurso && !enCurso.cancelada) return enCurso.promesa;
    const anterior = enCurso?.promesa ?? Promise.resolve(null);
    const pasada = { promesa: Promise.resolve<ResumenImportacion | null>(null), cancelada: false };
    pasada.promesa = anterior
      .then(() =>
        importarLista(lista, {
          pendientes: importacionPendientes,
          obrasPorMal: (ids) => obrasPorMal(cliente, ids),
          obra: (id) => obraPorId(cliente, id),
          buscar: (t) => fuentesFondo.buscar(t),
          ficha: async (slug) =>
            fichaVigenteDeCache(await episodiosLeer(slug).catch(() => null), Date.now()) ?? (await fuentesFondo.episodios(slug)),
          importar: importarSerie,
          descartar: importacionDescartar,
          refrescar: o.refrescar,
          alAvanzar: (a) => {
            if (!pasada.cancelada) o.alAvanzar(a);
          },
          cancelado: () => pasada.cancelada,
          ahoraMs: () => Date.now(),
        }),
      )
      .catch((e) => {
        console.error('importar lista:', e instanceof Error ? e.name : e);
        return null;
      })
      .finally(() => {
        if (enCurso === pasada) enCurso = null;
      });
    enCurso = pasada;
    return pasada.promesa;
  }

  /** Corta la pasada en curso antes de la obra siguiente. */
  function parar(): void {
    if (enCurso) enCurso.cancelada = true;
  }

  return { importar, parar };
}
