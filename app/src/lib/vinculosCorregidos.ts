/** Un vínculo con AniList que el repaso por malId corrigió (se enseña en Ajustes hasta que el usuario borra la lista). */
export interface VinculoCorregido {
  aid: number;
  titulo: string;
  antes: { anilistId: number; titulo: string };
  despues: { anilistId: number; titulo: string };
  /** Cuándo se corrigió (ms). */
  en: number;
}

const obra = (o: any): boolean => Boolean(o) && Number.isInteger(o.anilistId) && typeof o.titulo === 'string';
const valido = (x: any): x is VinculoCorregido =>
  Boolean(x) && Number.isInteger(x.aid) && typeof x.titulo === 'string' && obra(x.antes) && obra(x.despues) && Number.isFinite(x.en);

/** La lista guardada en el ajuste `vinculos_corregidos`; ausente, rota o con elementos raros, se queda con lo válido. */
export function leerCorregidos(texto: string | null): VinculoCorregido[] {
  if (!texto) return [];
  try {
    const v = JSON.parse(texto);
    return Array.isArray(v) ? v.filter(valido) : [];
  } catch {
    return [];
  }
}

/** Las nuevas primero; si una serie ya estaba, queda solo su corrección nueva. */
export function anadirCorregidos(previos: readonly VinculoCorregido[], nuevos: readonly VinculoCorregido[]): VinculoCorregido[] {
  const nuevosAids = new Set(nuevos.map((n) => n.aid));
  return [...nuevos, ...previos.filter((p) => !nuevosAids.has(p.aid))];
}
