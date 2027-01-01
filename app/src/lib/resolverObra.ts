import { confianza, UMBRAL_AUTO, UMBRAL_MINIMO, type MediaAnilist, type ResultadoBusqueda } from '../../../core/src/index.ts';
import type { SerieFuente } from './datos.ts';
import { titulosParaBuscar } from './emision.ts';

export interface RelacionAResolver {
  tipo: string;
  malId: number | null;
  episodios: number | null;
}

/** Lo que el resolvedor necesita de una obra de AniList. */
export interface ObraAResolver {
  anilistId: number;
  malId: number | null;
  tituloRomaji: string;
  tituloIngles: string | null;
  sinonimos: string[];
  relaciones: RelacionAResolver[];
}

export type Resolucion =
  | { tipo: 'serie'; aid: number; slug: string; titulo: string; por: 'titulo' | 'mal' | 'relacion' }
  | { tipo: 'no_esta' };

/** De la ficha de animeav1 solo importan su malId y cuántos episodios tiene. */
export interface FichaResumida {
  malId: number | null;
  episodios: number;
}

export interface DepsResolver {
  buscar(titulo: string): Promise<ResultadoBusqueda[]>;
  ficha(slug: string): Promise<FichaResumida>;
  /** Lista cerrada que se mira antes de buscar (Emisión pasa el catálogo de emisión de animeav1). */
  candidatosPrevios?: readonly ResultadoBusqueda[];
}

/** A partir de aquí el título basta: no se leen fichas. */
export const EXACTO = 0.99;
/** Fichas que se leen como mucho por obra (cada una es una petición si no está en caché). */
const MAX_FICHAS = 3;
/** Relaciones que pueden ser «la otra parte» de una serie que animeav1 junta. PARENT no: es la obra de un spin-off. */
const PARTES = new Set(['PREQUEL', 'SEQUEL']);

export type Puntuado = { res: ResultadoBusqueda; c: number };

export function aObraAResolver(
  m: Pick<MediaAnilist, 'anilistId' | 'malId' | 'tituloRomaji' | 'tituloIngles' | 'sinonimos' | 'relaciones'>,
): ObraAResolver {
  return {
    anilistId: m.anilistId,
    malId: m.malId,
    tituloRomaji: m.tituloRomaji,
    tituloIngles: m.tituloIngles,
    sinonimos: m.sinonimos,
    relaciones: m.relaciones.map((r) => ({ tipo: r.tipo, malId: r.malId ?? null, episodios: r.episodios ?? null })),
  };
}

const aCandidato = (obra: ObraAResolver) => ({
  anilistId: obra.anilistId,
  tituloRomaji: obra.tituloRomaji,
  tituloIngles: obra.tituloIngles,
  tituloNativo: null,
  sinonimos: obra.sinonimos,
  anio: null,
  episodios: null,
});

/** La serie de `lista` con el título de la obra, si está: el mismo resultado que `resolverObra`, pero sin pedir nada. */
export function porTituloExacto(obra: ObraAResolver, lista: readonly ResultadoBusqueda[]): SerieFuente | null {
  const candidato = aCandidato(obra);
  const mejor = lista
    .map((res) => ({ res, c: confianza({ titulo: res.title }, candidato) }))
    .filter((p) => p.c >= EXACTO)
    .sort((a, b) => b.c - a.c || a.res.aid - b.res.aid)[0];
  return mejor ? { aid: mejor.res.aid, slug: mejor.res.slug, titulo: mejor.res.title } : null;
}

/**
 * Las series de la fuente que pueden ser la obra, de más a menos parecidas: las de título ≥ 0,6 y solo las que da tiempo a
 * leer. Deja de buscar en cuanto un título es exacto. Con `minimo` busca con todos los títulos y devuelve todas las que lo
 * alcanzan. Lanza si falla la red.
 */
export async function candidatosDe(
  obra: ObraAResolver,
  deps: Pick<DepsResolver, 'buscar' | 'candidatosPrevios'>,
  minimo?: number,
): Promise<Puntuado[]> {
  const candidato = aCandidato(obra);
  const vistos = new Map<string, Puntuado>();
  const anadir = (lista: readonly ResultadoBusqueda[]) => {
    for (const res of lista) {
      const c = confianza({ titulo: res.title }, candidato);
      const previo = vistos.get(res.slug);
      if (!previo || c > previo.c) vistos.set(res.slug, { res, c });
    }
  };
  const orden = () => [...vistos.values()].sort((a, b) => b.c - a.c || a.res.aid - b.res.aid);

  anadir(deps.candidatosPrevios ?? []);
  const basta = () => minimo === undefined && (orden()[0]?.c ?? 0) >= EXACTO;
  if (!basta()) {
    for (const t of titulosParaBuscar(obra)) {
      anadir(await deps.buscar(t));
      if (basta()) break;
    }
  }
  if (minimo !== undefined) return orden().filter((p) => p.c >= minimo);
  return orden().filter((p) => p.c >= UMBRAL_MINIMO).slice(0, MAX_FICHAS);
}

/**
 * En qué serie de animeav1 está una obra de AniList. Título exacto → esa. Si no, se leen las fichas de los mejores
 * candidatos: mismo malId → esa; malId de una PREQUEL/SEQUEL y la ficha tiene más episodios que esa parte → esa
 * (animeav1 junta las partes, como Stone Ocean). Si ninguna ficha trae malId, decide el umbral de título (0,85).
 * Lanza si falla la red: eso no significa que animeav1 no la tenga.
 */
export async function resolverObra(obra: ObraAResolver, deps: DepsResolver): Promise<Resolucion> {
  const top = await candidatosDe(obra, deps);
  const serie = (p: Puntuado, por: 'titulo' | 'mal' | 'relacion'): Resolucion => ({
    tipo: 'serie', aid: p.res.aid, slug: p.res.slug, titulo: p.res.title, por,
  });
  if (top[0] && top[0].c >= EXACTO) return serie(top[0], 'titulo');

  let algunaFichaConMal = false;
  if (obra.malId !== null) {
    const partes = obra.relaciones.filter((r) => PARTES.has(r.tipo) && r.malId !== null);
    for (const p of top) {
      const f = await deps.ficha(p.res.slug);
      if (f.malId === null) continue;
      algunaFichaConMal = true;
      if (f.malId === obra.malId) return serie(p, 'mal');
      const parte = partes.find((r) => r.malId === f.malId);
      if (parte && (parte.episodios === null || f.episodios > parte.episodios)) return serie(p, 'relacion');
    }
  }
  if (!algunaFichaConMal && top[0] && top[0].c >= UMBRAL_AUTO) return serie(top[0], 'titulo');
  return { tipo: 'no_esta' };
}
