import type { ResultadoBusqueda } from '../../../core/src/index.ts';
import { episodiosGuardar, episodiosLeer } from './datos.ts';
import { fichaVigenteDeCache } from './fichaCache.ts';
import { fuentes, fuentesFondo } from './fuentes.ts';
import type { DepsResolver } from './resolverObra.ts';

/**
 * Lo que necesita `resolverObra` en la app. `alta` para lo que pide el usuario al pulsar; `baja` para el fondo. La ficha
 * sale de la caché de episodios si trae malId y es de menos de 24 h; si no, de la fuente. Solo `alta` la guarda en la
 * caché: el resultado del fondo ya se recuerda en `fuente_obra`, y guardar la ficha echaría de `episodios_cache` (con
 * tope de 500) las series de la biblioteca del usuario.
 */
export function depsResolver(prioridad: 'alta' | 'baja', candidatosPrevios?: readonly ResultadoBusqueda[]): DepsResolver {
  const f = prioridad === 'alta' ? fuentes : fuentesFondo;
  return {
    buscar: (t) => f.buscar(t),
    async ficha(slug) {
      const guardada = fichaVigenteDeCache(await episodiosLeer(slug).catch(() => null), Date.now());
      if (guardada) return { malId: guardada.malId, episodios: guardada.episodes.length };
      const fresca = await f.episodios(slug);
      if (prioridad === 'alta') await episodiosGuardar(slug, JSON.stringify(fresca)).catch(() => {});
      return { malId: fresca.malId ?? null, episodios: fresca.episodes.length };
    },
    candidatosPrevios,
  };
}
