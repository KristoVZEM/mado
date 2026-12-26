import { funciones } from './sistema.ts';

export type Seccion = 'inicio' | 'catalogo' | 'emision' | 'biblioteca' | 'historial' | 'descargas' | 'ajustes';

export interface ElementoCarril {
  id: Seccion;
  nombre: string;
}

/** Orden del carril. Cada sección se añade cuando existe. */
const TODAS: readonly ElementoCarril[] = [
  { id: 'inicio', nombre: 'Inicio' },
  { id: 'catalogo', nombre: 'Catálogo' },
  { id: 'emision', nombre: 'Emisión' },
  { id: 'biblioteca', nombre: 'Biblioteca' },
  { id: 'historial', nombre: 'Historial' },
  { id: 'descargas', nombre: 'Descargas' },
  { id: 'ajustes', nombre: 'Ajustes' },
];

export const CARRIL = TODAS.filter((e) => e.id !== 'descargas' || funciones.descargas);

export const SECCION_INICIAL: Seccion = 'inicio';

/** Iconos de 24×24 trazados con línea. */
export const ICONOS_SECCION: Record<Seccion, string> = {
  inicio: 'M3 11l9-8 9 8v10a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z',
  catalogo: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM21 21l-5-5',
  emision: 'M4 4h16v16H4zM4 9h16M9 4v16',
  biblioteca: 'M6 3h12a1 1 0 0 1 1 1v17l-7-4-7 4V4a1 1 0 0 1 1-1z',
  historial: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7v5l3 2',
  descargas: 'M12 4v11M7 10l5 5 5-5M5 20h14',
  ajustes:
    'M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M15 4a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM9 10a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM17 16a2 2 0 1 0 0 4 2 2 0 0 0 0-4z',
};
