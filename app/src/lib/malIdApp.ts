import { episodiosGuardar, episodiosLeer } from './datos.ts';
import { fichaDeCache } from './fichaCache.ts';
import { fuentesFondo } from './fuentes.ts';

/**
 * El id de MyAnimeList de una serie de animeav1: de la caché de episodios si lo tiene; si no, de la fuente con prioridad
 * baja (y la ficha se guarda en la caché). `null` si la fuente no lo trae; `undefined` si no se pudo saber (la fuente
 * falló), para que quien repasa sepa que tiene que reintentar. Nunca lanza.
 */
export async function malIdDeSerie(slug: string): Promise<number | null | undefined> {
  try {
    const guardada = fichaDeCache((await episodiosLeer(slug))?.datos ?? null);
    if (guardada?.malId) return guardada.malId;
    const fresca = await fuentesFondo.episodios(slug);
    await episodiosGuardar(slug, JSON.stringify(fresca)).catch(() => {});
    return fresca.malId;
  } catch (e) {
    console.error('malId de la serie:', e instanceof Error ? e.name : e);
    return undefined;
  }
}
