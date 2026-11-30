import type { Ficha } from '../../../core/src/index.ts';
import { fichaDeCache } from './fichaCache.ts';

export interface DepsDatosEs {
  /** El JSON guardado de la serie (caché de episodios), o `null` si nunca se pidió. */
  leerCache(slug: string): Promise<string | null>;
  guardarCache(slug: string, datos: string): Promise<void>;
  /** La ficha de la fuente; en la app, con prioridad baja para no hacer esperar a lo que abre el usuario. */
  pedir(slug: string): Promise<Ficha>;
}

/** Sinopsis (`null` si la fuente no tiene: entonces vale la de AniList) y géneros en español, de animeav1. */
export interface DatosEs {
  sinopsis: string | null;
  generos: string[];
}

const deFicha = (f: Ficha): DatosEs => ({ sinopsis: f.synopsis || null, generos: f.genres });

/**
 * Sinopsis y géneros para el carrusel de Inicio. Si la serie está en la caché de episodios se usan esos, sin pedir nada:
 * casi nunca cambian y la Ficha ya refresca la lista al abrirse. Si no está, se pide a la fuente y se guarda, para que
 * abrir la Ficha después sea instantáneo. `'fallo'` si la fuente falla. Nunca lanza.
 */
export async function datosEsCarrusel(deps: DepsDatosEs, slug: string): Promise<DatosEs | 'fallo'> {
  try {
    const guardada = fichaDeCache(await deps.leerCache(slug));
    if (guardada) return deFicha(guardada);
  } catch (e) {
    console.error('carrusel: no se pudo leer la caché', e instanceof Error ? e.name : e);
  }
  let fresca: Ficha;
  try {
    fresca = await deps.pedir(slug);
  } catch {
    return 'fallo';
  }
  try {
    await deps.guardarCache(slug, JSON.stringify(fresca));
  } catch (e) {
    console.error('carrusel: no se pudo guardar en la caché', e instanceof Error ? e.name : e);
  }
  return deFicha(fresca);
}
