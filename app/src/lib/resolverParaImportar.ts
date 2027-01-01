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

/** Segunda vuelta: cuántas fichas más se leen y a partir de qué parecido (Haikyuu!! 2nd Season frente a Second Season: 0,37). */
const FICHAS_DE_MAS = 5;
const MINIMO_DE_MAS = 0.3;

const ENTRE_PARTES = new Set(['PREQUEL', 'SEQUEL']);

/**
 * En qué serie de la fuente está una obra de la lista del usuario, con pruebas suficientes para vincularla. Más estricta que
 * `resolverObra`: siempre lee la ficha, y un título exacto solo vale si a la ficha o a la obra les falta el malId. Si las tres
 * más parecidas no sirven, lee algunas más, pero ahí solo vale el mismo malId: la fuente a veces titula de otra forma. Ante la
 * duda, no se añade. Lanza si falla la red.
 */
export async function resolverParaImportar(obra: MediaAnilist, deps: DepsResolverImportar): Promise<ResolucionImportar> {
  const aBuscar = aObraAResolver(obra);
  const buscadas = new Map<string, ResultadoBusqueda[]>();
  const buscar = async (titulo: string): Promise<ResultadoBusqueda[]> => {
    const lista = buscadas.get(titulo) ?? (await deps.buscar(titulo));
    buscadas.set(titulo, lista);
    return lista;
  };
  let otraParte = false;

  /** La página tiene malId: de qué obra es. Con las secuelas de esa obra se sabe si la que se busca es una de sus partes. */
  const porMal = async (res: ResultadoBusqueda, f: FichaImportar, malId: number): Promise<ResolucionImportar | null> => {
    const suya = elegirPorMal({ titulo: res.title, anio: f.anio, episodios: f.episodes.length }, await deps.obrasDeMal(malId));
    const primera = suya ?? (malId === obra.malId ? obra : null);
    if (primera) {
      const { cadena, reparto } = await repartoDe(primera, f, deps.obra);
      const partes = reparto.tipo === 'partes' ? reparto.partes : [];
      const medias = partes.length > 0 ? cadena.slice(0, partes.length) : [primera];
      if (medias.some((m) => m.anilistId === obra.anilistId)) {
        return { tipo: 'serie', serie: aSerie(res), medias, partes, confianza: CONFIANZA_CONFIRMADA };
      }
      if (malId === obra.malId || cadena.some((m) => m.anilistId === obra.anilistId)) otraParte = true;
    }
    if (obra.relaciones.some((r) => ENTRE_PARTES.has(r.tipo) && r.malId === malId)) otraParte = true;
    return null;
  };

  const top = await candidatosDe(aBuscar, { buscar });
  for (const { res, c } of top) {
    const f = await deps.ficha(res.slug);
    if (f.malId === null || obra.malId === null) {
      if (c >= EXACTO) return { tipo: 'serie', serie: aSerie(res), medias: [obra], partes: [], confianza: c };
      continue;
    }
    const r = await porMal(res, f, f.malId);
    if (r) return r;
  }

  if (obra.malId !== null) {
    const leidas = new Set(top.map((p) => p.res.slug));
    const mas = (await candidatosDe(aBuscar, { buscar }, MINIMO_DE_MAS)).filter((p) => !leidas.has(p.res.slug));
    for (const { res } of mas.slice(0, FICHAS_DE_MAS)) {
      const f = await deps.ficha(res.slug);
      if (f.malId !== obra.malId) continue;
      const r = await porMal(res, f, f.malId);
      if (r) return r;
    }
  }
  if (otraParte) return { tipo: 'no', motivo: 'otra_parte' };
  return { tipo: 'no', motivo: top.length === 0 ? 'no_esta' : 'sin_confirmar' };
}

const aSerie = (res: ResultadoBusqueda): SerieFuente => ({ aid: res.aid, slug: res.slug, titulo: res.title });
