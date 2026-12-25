import type { EntradaEmision, SerieFuente } from './datos.ts';
import { vigente } from './fuenteObra.ts';

const NOMBRES_DIA = ['Dom', 'Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb'];
const TRES_HORAS_MS = 3 * 60 * 60 * 1000;

/** Lunes a las 00:00 (hora local) de la semana de `ahoraMs`, en segundos desde 1970. */
export function inicioDeSemana(ahoraMs: number): number {
  const hoy = new Date(ahoraMs);
  const desdeLunes = (hoy.getDay() + 6) % 7; // lunes = 0 … domingo = 6
  return new Date(hoy.getFullYear(), hoy.getMonth(), hoy.getDate() - desdeLunes).getTime() / 1000;
}

export interface DiaAgenda {
  etiqueta: string;
  desdeS: number;
  hastaS: number;
}

/** Los 7 días de la semana (lunes a domingo) con sus límites en segundos; seguro frente a cambios de hora. */
export function diasDeSemana(inicioS: number): DiaAgenda[] {
  const lunes = new Date(inicioS * 1000);
  return Array.from({ length: 7 }, (_, i) => {
    const dia = new Date(lunes.getFullYear(), lunes.getMonth(), lunes.getDate() + i);
    const siguiente = new Date(lunes.getFullYear(), lunes.getMonth(), lunes.getDate() + i + 1);
    return {
      etiqueta: `${NOMBRES_DIA[dia.getDay()]} ${dia.getDate()}`,
      desdeS: dia.getTime() / 1000,
      hastaS: siguiente.getTime() / 1000,
    };
  });
}

/** Siete listas (una por día, de lunes a domingo) ordenadas por hora; lo que cae fuera de la semana se descarta. */
export function agruparAgenda(entradas: readonly EntradaEmision[], inicioS: number): EntradaEmision[][] {
  const dias = diasDeSemana(inicioS);
  const grupos: EntradaEmision[][] = dias.map(() => []);
  for (const e of entradas) {
    const i = dias.findIndex((d) => e.emiteEn >= d.desdeS && e.emiteEn < d.hastaS);
    if (i >= 0) grupos[i]!.push(e);
  }
  for (const g of grupos) g.sort((a, b) => a.emiteEn - b.emiteEn || a.anilistId - b.anilistId);
  return grupos;
}

/** Con `soloSigues`, deja solo las series que tienes en estado Viendo. */
export function filtrarSigues(entradas: readonly EntradaEmision[], soloSigues: boolean): EntradaEmision[] {
  return soloSigues ? entradas.filter((e) => e.estado === 1) : [...entradas];
}

/** Hora local de emisión en 24 horas: `09:05`. */
export function horaLocal(emiteEnS: number): string {
  const d = new Date(emiteEnS * 1000);
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}

/** La agenda se vuelve a pedir si nunca se cargó o la última carga tiene más de 3 horas. */
export function debeRefrescarAgenda(ultimaCargaMs: number | null, ahoraMs: number): boolean {
  return ultimaCargaMs === null || ahoraMs - ultimaCargaMs > TRES_HORAS_MS;
}

/** Máximo de títulos distintos que se prueban al buscar una emisión en animeav1 (cada uno es una petición). */
const MAX_TITULOS_BUSQUEDA = 4;

/**
 * Textos con los que buscar la serie en animeav1: romaji, inglés y alias, sin repetir y solo los que
 * llevan letras latinas (animeav1 no entiende los alias en japonés). Los alias incluyen a veces el nombre
 * de la obra principal (p. ej. el mini anime de una serie), lo que permite llegar a ella.
 */
export function titulosParaBuscar(e: Pick<EntradaEmision, 'tituloRomaji' | 'tituloIngles' | 'sinonimos'>): string[] {
  const vistos = new Set<string>();
  for (const t of [e.tituloRomaji, e.tituloIngles, ...e.sinonimos]) {
    const limpio = t?.trim();
    if (limpio && /[a-z]/i.test(limpio)) vistos.add(limpio);
  }
  return [...vistos].slice(0, MAX_TITULOS_BUSQUEDA);
}

/**
 * Lo que enseña la cabecera de Emisión: lo próximo que sale de lo que sigues (estado Viendo) en la semana y, si ya
 * salió todo, lo último que salió. `null` si no sigues nada de lo que se emite.
 */
export function proximoQueSigues(entradas: readonly EntradaEmision[], ahoraS: number): EntradaEmision | null {
  const mias = entradas.filter((e) => e.estado === 1);
  const proximas = mias.filter((e) => e.emiteEn > ahoraS).sort((a, b) => a.emiteEn - b.emiteEn);
  if (proximas[0]) return proximas[0];
  return mias.sort((a, b) => b.emiteEn - a.emiteEn)[0] ?? null;
}

/** Lo próximo que sale de toda la agenda (con banner, si lo hay): para cuando no sigues nada que se emita. */
export function proximoEnSalir(entradas: readonly EntradaEmision[], ahoraS: number): EntradaEmision | null {
  const proximas = entradas.filter((e) => e.emiteEn > ahoraS).sort((a, b) => a.emiteEn - b.emiteEn);
  return proximas.find((e) => e.banner) ?? proximas[0] ?? null;
}

const NOMBRES_DIA_LARGO = ['domingo', 'lunes', 'martes', 'miércoles', 'jueves', 'viernes', 'sábado'];

/** «Sale hoy», «Sale mañana», «Sale el jueves»; en pasado, «Salió hoy», «Salió ayer», «Salió el lunes». */
export function etiquetaSalida(emiteEnS: number, ahoraS: number): string {
  const dia = (s: number) => {
    const d = new Date(s * 1000);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  };
  const diff = Math.round((dia(emiteEnS) - dia(ahoraS)) / 86_400_000);
  const futuro = emiteEnS > ahoraS;
  const verbo = futuro ? 'Sale' : 'Salió';
  if (diff === 0) return `${verbo} hoy`;
  if (diff === 1) return `${verbo} mañana`;
  if (diff === -1) return `${verbo} ayer`;
  return `${verbo} el ${NOMBRES_DIA_LARGO[new Date(emiteEnS * 1000).getDay()]}`;
}

/** «Sale en 25 min», «Sale en 2 h 15 min» o «Ya salió». */
export function textoSale(emiteEnS: number, ahoraS: number): string {
  const min = Math.ceil((emiteEnS - ahoraS) / 60);
  if (min <= 0) return 'Ya salió';
  if (min < 60) return `Sale en ${min} min`;
  const h = Math.floor(min / 60);
  const resto = min % 60;
  return resto < 5 ? `Sale en ${h} h` : `Sale en ${h} h ${resto} min`;
}

/** Un episodio de una serie que sigues, ya emitido y que no has visto (`ultimoVisto` es el último que viste). */
export function sinVer(e: EntradaEmision, ahoraS: number, ultimoVisto: number | null | undefined): boolean {
  return e.estado === 1 && e.emiteEn <= ahoraS && (ultimoVisto ?? 0) < e.episodio;
}

/** La agenda solo enseña lo que se puede abrir en animeav1 (decisión del usuario, 2026-12-20). */
export function visibleEnAgenda(e: EntradaEmision): boolean {
  return e.aid !== null;
}

/** Hay que (re)comprobar la obra en animeav1: sin vínculo y sin comprobación vigente. */
export function necesitaComprobar(e: EntradaEmision, ahoraMs: number): boolean {
  if (e.vinculada) return false;
  return !vigente(e.comprobadoEn === null ? null : { serie: e.aid, comprobadoEn: e.comprobadoEn }, ahoraMs);
}

/** Obras a comprobar, una vez cada una: primero las del día `primero`, después el resto por hora de emisión. */
export function porComprobar(
  entradas: readonly EntradaEmision[],
  ahoraMs: number,
  primero: { desdeS: number; hastaS: number },
): EntradaEmision[] {
  const enDia = (e: EntradaEmision) => e.emiteEn >= primero.desdeS && e.emiteEn < primero.hastaS;
  const orden = [...entradas].sort((a, b) => Number(enDia(b)) - Number(enDia(a)) || a.emiteEn - b.emiteEn);
  const vistas = new Set<number>();
  return orden.filter((e) => {
    if (vistas.has(e.anilistId) || !necesitaComprobar(e, ahoraMs)) return false;
    vistas.add(e.anilistId);
    return true;
  });
}

/**
 * Anota en las entradas de una obra dónde está en animeav1 (o que no está) y, con `estado`, cómo la sigues: es lo
 * mismo que dará `emision_entre` en la siguiente carga, porque solo se comprueban obras sin vínculo. No modifica la lista.
 */
export function conResolucion(
  entradas: readonly EntradaEmision[],
  anilistId: number,
  serie: SerieFuente | null,
  ahoraMs: number,
  estado: number | null = null,
): EntradaEmision[] {
  return entradas.map((e) =>
    e.anilistId === anilistId
      ? { ...e, aid: serie?.aid ?? null, slug: serie?.slug ?? null, tituloSerie: serie?.titulo ?? null, estado: serie ? estado : null, comprobadoEn: ahoraMs }
      : e,
  );
}
