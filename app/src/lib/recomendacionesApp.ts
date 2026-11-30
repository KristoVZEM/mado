import { recomendaciones, type RecomendacionAnilist } from '../../../core/src/index.ts';
import { clienteAnilist } from './anilistCliente.ts';

/** Recomendaciones ya pedidas, por obra, mientras la app está abierta: volver a una Ficha no repite la petición. */
const enMemoria = new Map<number, Promise<RecomendacionAnilist[]>>();

/** Las recomendaciones de AniList de una obra. Si la petición falla se olvida, para reintentarla la próxima vez. */
export function recomendacionesDe(anilistId: number): Promise<RecomendacionAnilist[]> {
  let p = enMemoria.get(anilistId);
  if (!p) {
    p = recomendaciones(clienteAnilist, anilistId);
    enMemoria.set(anilistId, p);
    p.catch(() => enMemoria.delete(anilistId));
  }
  return p;
}
