import { fuenteObraGuardar, fuenteObraLeer } from './datos.ts';
import type { DepsDestino } from './destinoObra.ts';
import { obraDeAnilist } from './obraAnilistApp.ts';
import { depsResolver } from './resolverObraApp.ts';

/** Lo que pulsa el usuario va con prioridad alta en la cola de la fuente. */
export const depsDestino = (): DepsDestino => ({
  leerGuardada: fuenteObraLeer,
  guardar: fuenteObraGuardar,
  obra: obraDeAnilist,
  resolver: depsResolver('alta'),
  ahoraMs: Date.now(),
});
