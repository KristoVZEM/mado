import { textoTamano } from './descargasVista.ts';

/**
 * Lo que ocupa un minuto en el peor caso visto (Zilla, AV1 1080p a ~1,8 Mbps). Hay series que ocupan la mitad
 * (Spy x Family, ~0,85 Mbps): por eso la estimación se enseña como «hasta».
 */
export const BYTES_POR_MINUTO = 14 * 1024 * 1024;

/**
 * Episodios de un lote, en el orden de `numeros`, sin los que ya tienen fila (descargados o en cola). Sin `desde`, todos
 * («Todo»); con `desde`, ese y los posteriores («Desde N»).
 */
export function lote(numeros: readonly number[], yaEstan: ReadonlySet<number>, desde: number | null): number[] {
  return numeros.filter((n) => !yaEstan.has(n) && (desde === null || n >= desde));
}

/** `hasta 2,6 GB` para `n` episodios de `duracionMin` minutos; sin duración (sin vínculo con AniList), `null`. */
export function estimar(n: number, duracionMin: number | null | undefined): string | null {
  if (!duracionMin || duracionMin <= 0 || n <= 0) return null;
  return `hasta ${textoTamano(n * duracionMin * BYTES_POR_MINUTO)}`;
}
