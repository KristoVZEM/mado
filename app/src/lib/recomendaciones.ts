import type { RecomendacionAnilist } from '../../../core/src/index.ts';

/** Cuántas recomendaciones enseña la Ficha. */
export const MAX_RECOMENDACIONES = 8;

/**
 * Las recomendaciones que merece la pena enseñar, en el orden de AniList (más votadas primero): sin la propia obra,
 * sin las que ya salen en Relacionadas, sin repetidas y solo con valoración positiva.
 */
export function filtrarRecomendaciones(
  recomendaciones: readonly RecomendacionAnilist[],
  obra: { anilistId: number; relaciones: readonly { anilistId: number }[] },
): RecomendacionAnilist[] {
  const fuera = new Set([obra.anilistId, ...obra.relaciones.map((r) => r.anilistId)]);
  const salida: RecomendacionAnilist[] = [];
  for (const r of recomendaciones) {
    if (r.valoracion <= 0 || fuera.has(r.anilistId)) continue;
    fuera.add(r.anilistId);
    salida.push(r);
    if (salida.length === MAX_RECOMENDACIONES) break;
  }
  return salida;
}
