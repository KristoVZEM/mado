import type { Ficha } from '../../../core/src/index.ts';

/** Una serie con 20 000 episodios no existe: pasar de ahí es una caché corrupta o manipulada. */
const MAX_EPISODIOS = 20_000;

const finito = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

/**
 * La `Ficha` que se guardó como JSON, o `null` si no es una (JSON roto, otra forma, episodios mal formados). Título y
 * episodios son obligatorios; sinopsis, géneros, estado y año son decoración y, si no vienen bien, quedan vacíos. Se
 * valida igual que si llegara de la fuente: el texto guardado no se da por bueno.
 */
export function fichaDeCache(texto: unknown): Ficha | null {
  if (typeof texto !== 'string') return null;
  let crudo: any;
  try {
    crudo = JSON.parse(texto);
  } catch {
    return null;
  }
  if (crudo === null || typeof crudo !== 'object' || Array.isArray(crudo)) return null;
  if (typeof crudo.title !== 'string' || !Array.isArray(crudo.episodes) || crudo.episodes.length > MAX_EPISODIOS) return null;
  const episodes: Ficha['episodes'] = [];
  for (const e of crudo.episodes) {
    if (e === null || typeof e !== 'object' || !finito(e.id) || !finito(e.number)) return null;
    episodes.push({ id: e.id, number: e.number });
  }
  return {
    title: crudo.title,
    episodes,
    synopsis: typeof crudo.synopsis === 'string' ? crudo.synopsis : '',
    genres: Array.isArray(crudo.genres) ? crudo.genres.filter((g: unknown): g is string => typeof g === 'string') : [],
    status: typeof crudo.status === 'string' ? crudo.status : '',
    anio: Number.isInteger(crudo.anio) && crudo.anio >= 1900 && crudo.anio <= 2100 ? crudo.anio : null,
    // Las cachés de antes de guardarlo no lo traen: entonces `null`, y se pedirá a la fuente cuando haga falta.
    malId: Number.isInteger(crudo.malId) && crudo.malId >= 1 ? crudo.malId : null,
  };
}

/** Hasta cuándo se fía el resolvedor de una ficha guardada (el número de episodios cambia mientras la serie emite). */
const VIGENCIA_FICHA_MS = 24 * 3_600_000;

/** La ficha de una fila de la caché de episodios, solo si es reciente (menos de 24 h) y trae malId; si no, `null`. */
export function fichaVigenteDeCache(fila: { datos: string; consultadoEn: number } | null, ahoraMs: number): Ficha | null {
  if (!fila || ahoraMs - fila.consultadoEn >= VIGENCIA_FICHA_MS) return null;
  const f = fichaDeCache(fila.datos);
  return f?.malId ? f : null;
}
