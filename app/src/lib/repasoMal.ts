import { CONFIANZA_CONFIRMADA, elegirPorMal, type MediaAnilist } from '../../../core/src/index.ts';

/** Versión del repaso de vínculos automáticos por id de MyAnimeList (ajuste `anilist_repaso_mal`). */
export const VERSION_REPASO_MAL = 1;

/** Un vínculo `auto` con su obra y el malId que da animeav1 para la serie (`null` si no lo trae). */
export interface SerieRepasoMal {
  aid: number;
  slug: string;
  titulo: string;
  confianza: number;
  media: MediaAnilist;
  malId: number | null;
}

export type AccionRepasoMal = { tipo: 'sin-cambios' } | { tipo: 'confirmar' } | { tipo: 'corregir'; despues: MediaAnilist };

/** Qué malIds hay que preguntar a AniList: los de las series cuya obra vinculada no tiene ese malId. Sin repetir. */
export function malIdsAPreguntar(series: readonly SerieRepasoMal[]): number[] {
  const ids = new Set<number>();
  for (const s of series) if (s.malId !== null && s.media.malId !== s.malId) ids.add(s.malId);
  return [...ids];
}

/**
 * Qué hacer con un vínculo `auto` sabiendo el malId de la serie. `obras`: lo que devolvió AniList para ese malId
 * (`undefined` si no se preguntó). Si la obra vinculada coincide, se confirma (confianza 1); si el malId apunta a otra,
 * se corrige. Sin malId, o si AniList no trae nada, no se toca.
 */
export function accionRepasoMal(s: SerieRepasoMal, obras: readonly MediaAnilist[] | undefined): AccionRepasoMal {
  if (s.malId === null) return { tipo: 'sin-cambios' };
  const confirmar: AccionRepasoMal = s.confianza >= CONFIANZA_CONFIRMADA ? { tipo: 'sin-cambios' } : { tipo: 'confirmar' };
  if (s.media.malId === s.malId) return confirmar;
  const elegida = obras ? elegirPorMal({ titulo: s.titulo }, obras) : null;
  if (!elegida) return { tipo: 'sin-cambios' };
  if (elegida.anilistId === s.media.anilistId) return confirmar;
  return { tipo: 'corregir', despues: elegida };
}
