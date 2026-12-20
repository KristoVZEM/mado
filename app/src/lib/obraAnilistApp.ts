import { obraPorId, type MediaAnilist } from '../../../core/src/index.ts';
import { clienteAnilist } from './anilistCliente.ts';

/** La obra de AniList con su malId y sus relaciones (para abrir una relacionada o recomendada). */
export const obraDeAnilist = (anilistId: number): Promise<MediaAnilist | null> => obraPorId(clienteAnilist, anilistId);
