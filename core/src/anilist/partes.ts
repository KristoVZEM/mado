// animeav1 a veces junta en una página lo que AniList parte en varias obras (Spy x Family: 25 episodios, 12 + 13).
// Aquí se decide, sin red ni base, qué episodios de la página son de cada obra.

import type { MediaAnilist } from './tipos.ts';

export const MAX_PARTES = 6;
/** Episodios de más a partir de los cuales una secuela en emisión no se confunde con uno o dos especiales. */
const MIN_DE_LA_NUEVA = 3;

/** Tramo de la página que es de una obra. `hasta` es `null` si la obra se emite y no se sabe cuántos tendrá. */
export interface Parte {
  anilistId: number;
  desde: number;
  hasta: number | null;
}

export type ObraParte = Pick<MediaAnilist, 'anilistId' | 'malId' | 'episodios' | 'estado' | 'siguienteEp'>;

/** `ninguna`: seguro que no hay partes. `indeciso`: faltan datos o la emisión aún no lo aclara. */
export type Reparto = { tipo: 'partes'; partes: Parte[] } | { tipo: 'ninguna' } | { tipo: 'indeciso' };

/** Enteros de la página, sin repetir y en orden. Los decimales (17.5) son especiales y no cuentan. */
const enteros = (numeros: readonly number[]) =>
  [...new Set(numeros.filter((n) => Number.isInteger(n) && n >= 0))].sort((a, b) => a - b);

/** Si la página tiene más episodios (desde el 1) que la obra: solo entonces puede haber partes. */
export function sobranEpisodios(numeros: readonly number[], episodios: number | null): boolean {
  return episodios !== null && enteros(numeros).filter((n) => n >= 1).length > episodios;
}

function tramos(cadena: readonly ObraParte[], base: number): Parte[] {
  let desde = base;
  return cadena.map((o) => {
    const hasta = o.episodios === null ? null : desde + o.episodios - 1;
    const parte = { anilistId: o.anilistId, desde, hasta };
    desde = (hasta ?? desde) + 1;
    return parte;
  });
}

/**
 * Reparte los episodios de una página entre la obra vinculada (`cadena[0]`) y sus secuelas. Con todo terminado, la suma
 * debe ser exacta, desde el 1 o contando el episodio 0. Con la última en emisión, lo que sobra debe ser lo ya emitido o
 * uno menos.
 */
export function detectarPartes(numeros: readonly number[], malIdPagina: number | null, cadena: readonly ObraParte[]): Reparto {
  const primera = cadena[0];
  if (!primera || malIdPagina === null || primera.malId !== malIdPagina) return { tipo: 'ninguna' };
  const lista = enteros(numeros);
  const conCero = lista[0] === 0;
  const desdeUno = conCero ? lista.slice(1) : lista;
  const total = desdeUno.length;
  if (total === 0 || desdeUno.some((n, i) => n !== i + 1)) return { tipo: 'ninguna' };
  if (primera.episodios === null) return { tipo: 'indeciso' };
  if (total <= primera.episodios) return { tipo: 'ninguna' };

  let suma = primera.episodios;
  for (let k = 1; k < Math.min(cadena.length, MAX_PARTES); k++) {
    const o = cadena[k]!;
    const hasta = cadena.slice(0, k + 1);
    if (o.estado === 'RELEASING') {
      const emitidos = o.siguienteEp === null ? null : o.siguienteEp - 1;
      const sobra = total - suma;
      const alDia = emitidos !== null && (sobra === emitidos || sobra === emitidos - 1);
      if (!conCero && alDia && sobra >= MIN_DE_LA_NUEVA) return { tipo: 'partes', partes: tramos(hasta, 1) };
      return { tipo: 'indeciso' };
    }
    if (o.episodios === null) return { tipo: 'indeciso' };
    suma += o.episodios;
    if (suma === total) return { tipo: 'partes', partes: tramos(hasta, 1) };
    if (conCero && suma === total + 1) return { tipo: 'partes', partes: tramos(hasta, 0) };
    if (suma > total) return { tipo: 'ninguna' };
  }
  return { tipo: 'ninguna' };
}
