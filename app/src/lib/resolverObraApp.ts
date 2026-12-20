import type { ResultadoBusqueda } from '../../../core/src/index.ts';
import { episodiosGuardar, episodiosLeer } from './datos.ts';
import { fichaVigenteDeCache } from './fichaCache.ts';
import { fuentes, fuentesFondo } from './fuentes.ts';
import type { DepsResolver } from './resolverObra.ts';

/**
 * Lo que necesita `resolverObra` en la app. `alta` para lo que pide el usuario al pulsar; `baja` para el fondo. La ficha
 * sale de la caché de episodios si trae malId y es de menos de 24 h; si no, de la fuente, y se guarda en la caché.
 */
export function depsResolver(prioridad: 'alta' | 'baja', candidatosPrevios?: readonly ResultadoBusqueda[]): DepsResolver {
  const f = prioridad === 'alta' ? fuentes : fuentesFondo;
  return {
    buscar: (t) => f.buscar(t),
    async ficha(slug) {
      const guardada = fichaVigenteDeCache(await episodiosLeer(slug).catch(() => null), Date.now());
      if (guardada) return { malId: guardada.malId, episodios: guardada.episodes.length };
      const fresca = await f.episodios(slug);
      await episodiosGuardar(slug, JSON.stringify(fresca)).catch(() => {});
      return { malId: fresca.malId ?? null, episodios: fresca.episodes.length };
    },
    candidatosPrevios,
  };
}
