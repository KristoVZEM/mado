import { fuenteObraGuardar, fuenteObraLeer } from './datos.ts';
import type { DepsDestino } from './destinoObra.ts';
import { conLimite } from './limite.ts';
import { obraDeAnilist } from './obraAnilistApp.ts';
import { depsResolver } from './resolverObraApp.ts';

/** Lo que se espera a AniList al pulsar una obra: pasado esto se resuelve solo por título (y no se recuerda). */
export const ESPERA_ANILIST_MS = 5000;

/** Lo que pulsa el usuario va con prioridad alta en la cola de la fuente. */
export const depsDestino = (): DepsDestino => ({
  leerGuardada: fuenteObraLeer,
  guardar: fuenteObraGuardar,
  obra: (id) => conLimite(obraDeAnilist(id), ESPERA_ANILIST_MS),
  resolver: depsResolver('alta'),
  ahoraMs: Date.now(),
});
