import type { AvanceImportacion, ResumenImportacion } from './importarLista.ts';

/** Cómo va o cómo acabó la última pasada del importador. `fin: null`: en marcha. */
export type EstadoImportacion = AvanceImportacion & { fin: ResumenImportacion['fin'] | null };

/** `null` si no hay nada que contar: una pasada que no trajo nada nuevo. */
export function textoImportacion(i: EstadoImportacion): string | null {
  if (i.fin === null) return `Trayendo tu lista: ${i.hechas} de ${i.total}.`;
  const frases: string[] = [];
  if (i.anadidas > 0) frases.push(i.anadidas === 1 ? 'Se añadió 1 serie.' : `Se añadieron ${i.anadidas} series.`);
  const quedan = i.total - i.hechas;
  if (i.fin === 'incompleta' && quedan > 0) {
    frases.push(`${quedan === 1 ? 'Queda 1 serie' : `Quedan ${quedan} series`} por buscar. Mado seguirá más tarde.`);
  }
  return frases.join(' ') || null;
}

export const textoNoAnadidas = (n: number): string =>
  n === 1 ? '1 serie de tu lista no se añadió.' : `${n} series de tu lista no se añadieron.`;

export const textoPorBuscar = (n: number): string =>
  n === 1 ? 'Se buscará 1 serie de tu lista que no está en este equipo.' : `Se buscarán ${n} series de tu lista que no están en este equipo.`;
