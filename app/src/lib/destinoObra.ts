import { confianza, UMBRAL_AUTO, type ResultadoBusqueda } from '../../../core/src/index.ts';

/** Una obra de AniList que se quiere abrir desde la Ficha (relacionada o recomendada). */
export interface ObraAnilist {
  anilistId: number;
  titulo: string;
}

/** `ficha`: abrir ese resultado; `misma`: es la serie que ya está abierta; `catalogo`: buscar el título a mano. */
export type DestinoObra = { tipo: 'ficha'; res: ResultadoBusqueda } | { tipo: 'misma' } | { tipo: 'catalogo' };

/**
 * A dónde lleva una obra de AniList, dados los resultados de buscar su título en animeav1. Se toma el mejor
 * resultado, no el primero que pase el umbral (las temporadas hermanas se parecen). Si es la serie que ya está
 * abierta, no se reabre: AniList a veces parte en varias obras lo que animeav1 junta en una (Steel Ball Run).
 */
export function destinoDeObra(resultados: readonly ResultadoBusqueda[], obra: ObraAnilist, slugActual: string): DestinoObra {
  const candidato = {
    anilistId: obra.anilistId,
    tituloRomaji: obra.titulo,
    tituloIngles: null,
    tituloNativo: null,
    sinonimos: [],
    anio: null,
    episodios: null,
  };
  let mejor: { res: ResultadoBusqueda; c: number } | null = null;
  for (const res of resultados) {
    const c = confianza({ titulo: res.title }, candidato);
    if (!mejor || c > mejor.c) mejor = { res, c };
  }
  if (!mejor || mejor.c < UMBRAL_AUTO) return { tipo: 'catalogo' };
  return mejor.res.slug === slugActual ? { tipo: 'misma' } : { tipo: 'ficha', res: mejor.res };
}
