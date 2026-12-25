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
