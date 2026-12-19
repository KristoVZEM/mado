import type { EstadoFila, IdiomaDescarga } from './descargas.ts';

/** De dónde sale el vídeo: el archivo descargado o la fuente. Con streaming, la descarga de otro idioma queda de reserva. */
export type Origen = { tipo: 'local' } | { tipo: 'stream'; alternativaLocal: IdiomaDescarga | null };

/** Lo que pide quien abre el Reproductor: `local` (pantalla Descargas) fuerza la descarga; `stream` la salta. */
export type OrigenPedido = 'local' | 'stream';

/**
 * Lo local manda si la descarga está completa, su archivo está y el idioma coincide (o se pide desde Descargas). Con
 * otro idioma manda el streaming y la descarga se ofrece si este falla. Si no se sabe si el archivo está (`falta`
 * `null`, raíz sin respuesta), no se arriesga: streaming.
 */
export function decidirOrigen(
  fila: { estado: EstadoFila; idioma: IdiomaDescarga; falta: boolean | null } | undefined,
  idioma: IdiomaDescarga,
  pedido: OrigenPedido | undefined,
): Origen {
  const usable = pedido !== 'stream' && fila?.estado === 'completa' && fila.falta === false;
  if (!usable) return { tipo: 'stream', alternativaLocal: null };
  if (fila.idioma === idioma || pedido === 'local') return { tipo: 'local' };
  return { tipo: 'stream', alternativaLocal: fila.idioma };
}
