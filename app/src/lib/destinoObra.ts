import type { MediaAnilist } from '../../../core/src/index.ts';
import type { FilaFuenteObra, SerieFuente } from './datos.ts';
import { vigente } from './fuenteObra.ts';
import { aObraAResolver, resolverObra, type DepsResolver, type ObraAResolver } from './resolverObra.ts';

/** `ficha`: abrir esa serie; `misma`: es la serie que ya está abierta; `catalogo`: buscar el título a mano. */
export type DestinoObra = { tipo: 'ficha'; serie: SerieFuente } | { tipo: 'misma' } | { tipo: 'catalogo' };

export interface DepsDestino {
  leerGuardada(anilistId: number): Promise<FilaFuenteObra | null>;
  guardar(anilistId: number, serie: SerieFuente | null): Promise<void>;
  /** La obra en AniList (malId y relaciones). Puede fallar: entonces se resuelve solo por título. */
  obra(anilistId: number): Promise<MediaAnilist | null>;
  resolver: DepsResolver;
  ahoraMs: number;
}

/**
 * A dónde lleva una obra de AniList pulsada en la Ficha (relacionada o recomendada). Lo comprobado y vigente se usa
 * tal cual. Si la obra comparte malId con la serie abierta, es esa misma (AniList parte lo que animeav1 junta). Si no,
 * se resuelve (título y malId) y se recuerda, salvo que AniList no haya respondido (resultado solo por título). Lanza si falla la red de la fuente.
 */
export async function destinoDeObra(
  o: { anilistId: number; titulo: string },
  abierta: { aid: number; malId: number | null },
  deps: DepsDestino,
): Promise<DestinoObra> {
  const aDestino = (s: SerieFuente | null): DestinoObra =>
    !s ? { tipo: 'catalogo' } : s.aid === abierta.aid ? { tipo: 'misma' } : { tipo: 'ficha', serie: s };

  const guardada = await deps.leerGuardada(o.anilistId).catch(() => null);
  if (vigente(guardada, deps.ahoraMs)) return aDestino(guardada!.serie);

  const media = await deps.obra(o.anilistId).catch((e) => {
    console.error('obra de AniList', e instanceof Error ? e.name : e);
    return null;
  });
  if (media?.malId != null && media.malId === abierta.malId) return { tipo: 'misma' };

  const obra: ObraAResolver = media
    ? aObraAResolver(media)
    : { anilistId: o.anilistId, malId: null, tituloRomaji: o.titulo, tituloIngles: null, sinonimos: [], relaciones: [] };
  const r = await resolverObra(obra, deps.resolver);
  const serie = r.tipo === 'serie' ? { aid: r.aid, slug: r.slug, titulo: r.titulo } : null;
  // Sin la obra de AniList solo hubo título (sin malId ni relaciones): un resultado degradado no se fija 30 días.
  if (media) await deps.guardar(o.anilistId, serie).catch((e) => console.error('fuente_obra', e instanceof Error ? e.name : e));
  return aDestino(serie);
}
