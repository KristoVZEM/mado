import { detectarPartes, MAX_PARTES, sobranEpisodios, type Ficha, type MediaAnilist, type Parte } from '../../../core/src/index.ts';

export interface DepsPartes {
  /** Una obra por su id de AniList. Lanza si falla la red. */
  obra(anilistId: number): Promise<MediaAnilist | null>;
  guardarMedia(m: MediaAnilist): Promise<unknown>;
  /** Vacío = una sola obra. Devuelve si cambió algo. */
  guardarPartes(aid: number, primera: number, partes: Parte[]): Promise<boolean>;
}

/** Lo que animeav1 puede juntar en una página. Películas, OVA y especiales van aparte. */
const FORMATOS = new Set(['TV', 'ONA']);

/** La obra y sus secuelas por orden, hasta reunir `total` episodios. Entre varias secuelas, la más antigua. */
export async function cadenaDeSecuelas(primera: MediaAnilist, total: number, obra: DepsPartes['obra']): Promise<MediaAnilist[]> {
  const cadena = [primera];
  let suma = primera.episodios ?? 0;
  while (cadena.length < MAX_PARTES && suma < total) {
    const candidatas: MediaAnilist[] = [];
    for (const r of cadena.at(-1)!.relaciones) {
      if (r.tipo !== 'SEQUEL' || cadena.some((c) => c.anilistId === r.anilistId)) continue;
      const m = await obra(r.anilistId);
      if (m && FORMATOS.has(m.formato ?? '')) candidatas.push(m);
    }
    candidatas.sort((a, b) => (a.anio ?? Infinity) - (b.anio ?? Infinity) || a.anilistId - b.anilistId);
    const siguiente = candidatas[0];
    if (!siguiente) break;
    cadena.push(siguiente);
    if (siguiente.episodios === null) break;
    suma += siguiente.episodios;
  }
  return cadena;
}

/**
 * Mira si la página de una serie junta varias obras de AniList y guarda el reparto. Solo pregunta a AniList si hay más
 * episodios que en la obra vinculada. Devuelve si cambió algo. Lanza si falla la red: entonces no se guarda nada.
 */
export async function revisarPartes(
  aid: number,
  media: MediaAnilist,
  ficha: Pick<Ficha, 'malId' | 'episodes'>,
  deps: DepsPartes,
): Promise<boolean> {
  const numeros = ficha.episodes.map((e) => e.number);
  const total = numeros.filter(Number.isInteger).length;
  const cadena =
    ficha.malId !== null && ficha.malId === media.malId && sobranEpisodios(numeros, media.episodios)
      ? await cadenaDeSecuelas(media, total, deps.obra)
      : [media];
  const r = detectarPartes(numeros, ficha.malId, cadena);
  if (r.tipo === 'indeciso') return false;
  if (r.tipo === 'ninguna') return deps.guardarPartes(aid, media.anilistId, []);
  for (const m of cadena.slice(1, r.partes.length)) await deps.guardarMedia(m); // la tabla de partes las referencia
  return deps.guardarPartes(aid, media.anilistId, r.partes);
}
