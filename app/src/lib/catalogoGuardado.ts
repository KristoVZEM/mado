import type { ResultadoBusqueda } from '../../../core/src/index.ts';
import { LISTADOS, type ListadoId } from './listados.ts';

/** Solo se guarda la primera página: lo que se ve al entrar en el Catálogo. */
const MAX_POR_FILA = 20;

export type FilasGuardadas = Partial<Record<ListadoId, ResultadoBusqueda[]>>;

function esSerie(x: unknown): x is ResultadoBusqueda {
  const s = x as Partial<ResultadoBusqueda> | null;
  return typeof s?.aid === 'number' && typeof s.slug === 'string' && typeof s.title === 'string';
}

/** Las filas del Catálogo de la última vez. Lo que falte o tenga otra forma se ignora. */
export function leerFilas(crudo: string | null): FilasGuardadas {
  let datos: Record<string, unknown> | null;
  try {
    datos = JSON.parse(crudo ?? 'null');
  } catch {
    return {};
  }
  const filas: FilasGuardadas = {};
  for (const { id } of LISTADOS) {
    const lista = datos?.[id];
    const series = Array.isArray(lista) ? lista.filter(esSerie) : [];
    if (series.length > 0) filas[id] = series;
  }
  return filas;
}

export function textoDeFilas(filas: FilasGuardadas): string {
  return JSON.stringify(Object.fromEntries(Object.entries(filas).map(([id, series]) => [id, series.slice(0, MAX_POR_FILA)])));
}
