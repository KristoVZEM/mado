import { listen } from '@tauri-apps/api/event';
import { funciones } from './sistema.ts';
import { listarDescargas, type EstadoCola, type FilaDescarga } from './descargas.ts';

export const colaDescargas = $state<{ estado: EstadoCola; filas: FilaDescarga[]; cargada: boolean }>({
  estado: { activa: null, pausada: false, motivoCola: null, streaming: false, cambio: -1 },
  filas: [],
  cargada: false,
});

let ultimo = -1;
/** Sube con cada lectura pedida: una respuesta vieja que llega tarde no pisa a una más nueva. */
let secuencia = 0;

export async function recargarDescargas(): Promise<void> {
  const mia = ++secuencia;
  try {
    const filas = await listarDescargas();
    if (mia !== secuencia) return;
    colaDescargas.filas = filas;
    colaDescargas.cargada = true;
  } catch (e) {
    console.error(e);
  }
}

/**
 * Carga la lista y la mantiene al día: se relee solo cuando `cambio` avanza, no en cada avance de progreso. La escucha
 * va antes de la primera lectura para no perder un cambio que llegue entre medias.
 */
export async function montarColaDescargas(): Promise<() => void> {
  const quitar = await listen<EstadoCola>('descargas://estado', ({ payload }) => {
    colaDescargas.estado = payload;
    if (payload.cambio !== ultimo) {
      ultimo = payload.cambio;
      void recargarDescargas();
    }
  });
  await recargarDescargas();
  return quitar;
}

/** Al arrancar, el Reproductor puede abrirse antes de la primera carga de la lista: se carga entonces. */
export async function asegurarFilasDescargas(): Promise<void> {
  if (funciones.descargas && !colaDescargas.cargada) await recargarDescargas();
}

export function filaDe(aid: number, numero: number): FilaDescarga | undefined {
  return colaDescargas.filas.find((f) => f.aid === aid && f.numero === numero);
}
