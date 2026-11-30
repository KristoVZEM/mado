import type { Ficha, Idioma } from '../../../core/src/index.ts';
import { idiomaGuardado } from './continuar.ts';
import { episodioPrincipal, type Principal, type ProgresoEp } from './episodiosFicha.ts';
import { fichaDeCache } from './fichaCache.ts';

/** Lo que hace falta para empezar un episodio fuera de la Ficha. La versión real está en `reanudarApp.ts`. */
export interface DepsReanudar {
  /** La fila guardada de la lista de episodios (caché del #25) con su fecha (ms), o `null`. */
  leerCache(slug: string): Promise<{ datos: string; consultadoEn: number } | null>;
  /** Guarda la lista fresca (JSON) en esa caché. */
  guardarCache(slug: string, datos: string): Promise<void>;
  /** Hora actual en ms. */
  ahora(): number;
  /** La lista fresca, de la fuente. */
  pedir(slug: string): Promise<Ficha>;
  /** Idioma recordado de la serie (`idioma:<aid>`). */
  leerIdioma(aid: number): Promise<string | null>;
  idiomaDefecto(): Promise<Idioma>;
  vistos(aid: number): Promise<number[]>;
  /** Del más reciente al más antiguo, como `progreso_de_serie`. */
  progresos(aid: number): Promise<ProgresoEp[]>;
}

interface SerieMin {
  aid: number;
  slug: string;
}

/** Más vieja que esto, la lista guardada ya no se da por buena: pudo salir un episodio y el reproductor se quedaría corto. */
export const MAX_EDAD_CACHE_MS = 6 * 60 * 60 * 1000;

const numerosDe = (f: Ficha) => f.episodes.map((e) => e.number).sort((a, b) => a - b);

/**
 * La lista guardada si sirve; si no, la de la fuente (que se guarda). `deCache` dice de dónde salió.
 * La guardada sirve solo si tiene menos de `MAX_EDAD_CACHE_MS` y, si se pide un episodio, lo contiene y no es el
 * último: para encontrar el siguiente el reproductor necesita la lista real, que una caché vieja no tendría.
 * Con `vieja`, si la fuente falla y había una guardada que no servía, se usa esa (`fuenteFallo`) en vez de lanzar: para
 * ofrecer un episodio en el menú vale; para reproducir no (sin fuente no hay vídeo).
 */
async function lista(
  deps: DepsReanudar,
  slug: string,
  numero?: number,
  vieja = false,
): Promise<{ numeros: number[]; deCache: boolean; fuenteFallo: boolean }> {
  let descartada: number[] | null = null;
  try {
    const fila = await deps.leerCache(slug);
    const guardada = fila ? fichaDeCache(fila.datos) : null;
    if (fila && guardada && guardada.episodes.length > 0) {
      const numeros = numerosDe(guardada);
      const reciente = deps.ahora() - fila.consultadoEn < MAX_EDAD_CACHE_MS;
      const sirve = numero === undefined || (numeros.includes(numero) && numero !== numeros[numeros.length - 1]);
      if (reciente && sirve) return { numeros, deCache: true, fuenteFallo: false };
      descartada = numeros;
    }
  } catch (e) {
    console.error('reanudar: no se pudo leer la caché de episodios', e instanceof Error ? e.name : e);
  }
  let ficha: Ficha;
  try {
    ficha = await deps.pedir(slug);
  } catch (e) {
    if (vieja && descartada) return { numeros: descartada, deCache: true, fuenteFallo: true };
    throw e;
  }
  try {
    await deps.guardarCache(slug, JSON.stringify(ficha));
  } catch (e) {
    console.error('reanudar: no se pudo guardar la caché de episodios', e instanceof Error ? e.name : e);
  }
  return { numeros: numerosDe(ficha), deCache: false, fuenteFallo: false };
}

/** Qué episodio ofrecer: el mismo criterio que el botón grande de la Ficha. `null` si la serie no tiene episodios. */
export async function principalDeSerie(deps: DepsReanudar, serie: SerieMin): Promise<Principal | null> {
  const [{ numeros, deCache, fuenteFallo }, vistos, progresos] = await Promise.all([
    lista(deps, serie.slug, undefined, true),
    deps.vistos(serie.aid),
    deps.progresos(serie.aid),
  ]);
  const conjunto = new Set(vistos);
  const principal = episodioPrincipal(numeros, conjunto, progresos);
  // Si la fuente acaba de fallar, volver a preguntarle solo alargaría la espera.
  if (!deCache || fuenteFallo || principal?.tipo !== 'repetir') return principal;
  // Todo visto según la lista guardada: puede haber salido un episodio nuevo, se confirma con la fuente.
  try {
    return episodioPrincipal(numerosDe(await deps.pedir(serie.slug)), conjunto, progresos);
  } catch (e) {
    console.error('reanudar: no se pudo confirmar con la fuente', e instanceof Error ? e.name : e);
    return principal;
  }
}

/** Lista e idioma para abrir el reproductor en `numero`. Lanza si el episodio ya no existe o la fuente falla. */
export async function prepararReproduccion(
  deps: DepsReanudar,
  serie: SerieMin,
  numero: number,
): Promise<{ numeros: number[]; numero: number; idioma: Idioma }> {
  const [{ numeros }, idioma, defecto] = await Promise.all([
    lista(deps, serie.slug, numero),
    deps.leerIdioma(serie.aid).catch(() => null),
    deps.idiomaDefecto(),
  ]);
  if (!numeros.includes(numero)) throw new Error(`El episodio ${numero} ya no está en la lista.`);
  return { numeros, numero, idioma: idiomaGuardado(idioma, defecto) };
}
