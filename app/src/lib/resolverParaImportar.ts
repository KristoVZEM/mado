import { CONFIANZA_CONFIRMADA, elegirPorMal, type Ficha, type MediaAnilist, type Parte, type ResultadoBusqueda } from '../../../core/src/index.ts';
import type { MotivoDescarte, SerieFuente } from './datos.ts';
import { repartoDe } from './partes.ts';
import { aObraAResolver, candidatosDe, EXACTO } from './resolverObra.ts';

export type FichaImportar = Pick<Ficha, 'malId' | 'episodes' | 'anio'>;

/** Todas lanzan si falla la red. */
export interface DepsResolverImportar {
  buscar(titulo: string): Promise<ResultadoBusqueda[]>;
  ficha(slug: string): Promise<FichaImportar>;
  /** Las obras de AniList con ese id de MyAnimeList (varias si AniList parte lo que MAL junta). */
  obrasDeMal(malId: number): Promise<MediaAnilist[]>;
  obra(anilistId: number): Promise<MediaAnilist | null>;
}

export type ResolucionImportar =
  /** `medias`: la obra o, si la página junta varias, todas y en orden. */
  | { tipo: 'serie'; serie: SerieFuente; medias: MediaAnilist[]; partes: Parte[]; confianza: number }
  | { tipo: 'no'; motivo: Exclude<MotivoDescarte, 'quitada'> };

const ENTRE_PARTES = new Set(['PREQUEL', 'SEQUEL']);

/**
 * En qué serie de la fuente está una obra de la lista del usuario, con pruebas suficientes para vincularla. Más estricta que
 * `resolverObra`: siempre lee la ficha, y un título exacto solo vale si a la ficha o a la obra les falta el malId. Ante la
 * duda, no se añade. Lanza si falla la red.
 */
export async function resolverParaImportar(obra: MediaAnilist, deps: DepsResolverImportar): Promise<ResolucionImportar> {
  const top = await candidatosDe(aObraAResolver(obra), deps);
  if (top.length === 0) return { tipo: 'no', motivo: 'no_esta' };

  let otraParte = false;
  for (const { res, c } of top) {
    const f = await deps.ficha(res.slug);
    const serie: SerieFuente = { aid: res.aid, slug: res.slug, titulo: res.title };
    if (f.malId === null || obra.malId === null) {
      if (c >= EXACTO) return { tipo: 'serie', serie, medias: [obra], partes: [], confianza: c };
      continue;
    }

    // De qué obra es la página. Con las secuelas de esa obra se sabe si la que se busca es una de sus partes.
    const suya = elegirPorMal({ titulo: res.title, anio: f.anio, episodios: f.episodes.length }, await deps.obrasDeMal(f.malId));
    const primera = suya ?? (f.malId === obra.malId ? obra : null);
    if (primera) {
      const { cadena, reparto } = await repartoDe(primera, f, deps.obra);
      const partes = reparto.tipo === 'partes' ? reparto.partes : [];
      const medias = partes.length > 0 ? cadena.slice(0, partes.length) : [primera];
      if (medias.some((m) => m.anilistId === obra.anilistId)) {
        return { tipo: 'serie', serie, medias, partes, confianza: CONFIANZA_CONFIRMADA };
      }
      if (f.malId === obra.malId || cadena.some((m) => m.anilistId === obra.anilistId)) otraParte = true;
    }
    if (obra.relaciones.some((r) => ENTRE_PARTES.has(r.tipo) && r.malId === f.malId)) otraParte = true;
  }
  return { tipo: 'no', motivo: otraParte ? 'otra_parte' : 'sin_confirmar' };
}
