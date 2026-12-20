/** Cuánto se fía la app de lo comprobado (como los populares de Inicio): lo que no está se repasa antes, por si llega. */
export const VIGENCIA_ENCONTRADA_MS = 30 * 86_400_000;
export const VIGENCIA_NO_ESTA_MS = 3 * 86_400_000;

export function vigente(f: { serie: unknown | null; comprobadoEn: number } | null, ahoraMs: number): boolean {
  if (!f) return false;
  return ahoraMs - f.comprobadoEn < (f.serie ? VIGENCIA_ENCONTRADA_MS : VIGENCIA_NO_ESTA_MS);
}
