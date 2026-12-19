import { ajustes } from './ajustes.svelte.ts';
import { idiomaGuardado } from './continuar.ts';
import { episodiosLeer, leerAjuste } from './datos.ts';
import { encolarDescargas } from './descargas.ts';
import { colaDescargas } from './descargas.svelte.ts';
import { fichaDeCache } from './fichaCache.ts';
import { lote } from './lotesDescarga.ts';

type Serie = { aid: number; slug: string; titulo: string };

/** Números de episodio de la ficha guardada, de menor a mayor; `null` si la serie no se ha abierto nunca. Sin red. */
export async function numerosEnCache(slug: string): Promise<number[] | null> {
  const ficha = fichaDeCache((await episodiosLeer(slug))?.datos ?? null);
  return ficha ? ficha.episodes.map((e) => e.number).sort((a, b) => a - b) : null;
}

/** Episodios que ya tienen fila de descarga (completos o en cola). */
export function conFila(aid: number): Set<number> {
  return new Set(colaDescargas.filas.filter((f) => f.aid === aid).map((f) => f.numero));
}

/** Qué pondría en la cola «Descargar todo»: lo que falta de la ficha guardada. `null` sin ficha guardada. */
export async function faltanPorDescargar(s: Serie): Promise<number[] | null> {
  const numeros = await numerosEnCache(s.slug);
  return numeros ? lote(numeros, conFila(s.aid), null) : null;
}

/** «Descargar todo» desde fuera de la Ficha: lo que falta, en el idioma que se recuerda para la serie. */
export async function descargarTodo(s: Serie): Promise<number> {
  const [faltan, guardado] = await Promise.all([faltanPorDescargar(s), leerAjuste(`idioma:${s.aid}`).catch(() => null)]);
  if (!faltan || faltan.length === 0) return 0;
  return encolarDescargas(s, faltan, idiomaGuardado(guardado, ajustes.idiomaDefecto));
}
