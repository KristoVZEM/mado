import { listen } from '@tauri-apps/api/event';
import { listarDescargas, type EstadoCola, type FilaDescarga } from './descargas.ts';

export const colaDescargas = $state<{ estado: EstadoCola; filas: FilaDescarga[] }>({
  estado: { activa: null, pausada: false, motivoCola: null, cambio: -1 },
  filas: [],
});

let ultimo = -1;

async function recargar() {
  colaDescargas.filas = await listarDescargas().catch((e) => {
    console.error(e);
    return colaDescargas.filas;
  });
}

/** Carga la lista y la mantiene al día: se relee solo cuando `cambio` avanza, no en cada avance de progreso. */
export async function montarColaDescargas(): Promise<() => void> {
  await recargar();
  return listen<EstadoCola>('descargas://estado', ({ payload }) => {
    colaDescargas.estado = payload;
    if (payload.cambio !== ultimo) {
      ultimo = payload.cambio;
      void recargar();
    }
  });
}

/** Al arrancar, el Reproductor puede abrirse antes de la primera carga de la lista: se carga entonces. */
export async function asegurarFilasDescargas(): Promise<void> {
  if (colaDescargas.filas.length === 0) await recargar();
}

export function filaDe(aid: number, numero: number): FilaDescarga | undefined {
  return colaDescargas.filas.find((f) => f.aid === aid && f.numero === numero);
}
