import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { Playable } from '../../../core/src/index.ts';
import type { EventoMpv } from './eventosMpv.ts';

/** Las únicas propiedades que Rust deja cambiar (`validar_propiedad` en `reglas_video.rs`), con su tipo. */
export interface PropiedadesFijables {
  pause: boolean;
  mute: boolean;
  keepaspect: boolean;
  volume: number;
  speed: number;
  panscan: number;
  hwdec: string;
}

export function iniciar(hwdec: string): Promise<void> {
  return invoke('mpv_iniciar', { hwdec });
}

export function fijar<K extends keyof PropiedadesFijables>(propiedad: K, valor: PropiedadesFijables[K]): Promise<void> {
  return invoke('mpv_fijar', { propiedad, valor });
}

/** `url` ya validada con `validarUrlDeStream`; Rust la vuelve a validar junto con el agente y las cabeceras. */
export function cargar(p: Playable, url: string, inicio?: number): Promise<void> {
  const desde = inicio !== undefined && Number.isFinite(inicio) && inicio > 0 ? inicio : null;
  return invoke('mpv_cargar', { url, inicio: desde, userAgent: p.userAgent, cabeceras: p.headers });
}

/** Un episodio descargado, por su fila: Rust saca la ruta de la base (la ventana nunca pasa rutas). */
export function cargarDescarga(aid: number, numero: number, inicio?: number): Promise<void> {
  const desde = inicio !== undefined && Number.isFinite(inicio) && inicio > 0 ? inicio : null;
  return invoke('cargar_descarga', { aid, numero, inicio: desde });
}

export function saltar(segundos: number, modo: 'relativo' | 'absoluto'): Promise<void> {
  return invoke('mpv_saltar', { segundos, modo });
}

export function detener(): Promise<void> {
  return invoke('mpv_detener');
}

export function cerrar(): Promise<void> {
  return invoke('mpv_cerrar');
}

/** Solo en Android: el Reproductor va sin las barras del sistema y, en un móvil, en horizontal. */
export function pantallaDeVideo(activa: boolean): Promise<void> {
  return invoke('pantalla_video', { activa });
}

export function alEvento(f: (evento: EventoMpv) => void): Promise<UnlistenFn> {
  return listen<EventoMpv>('mpv', (e) => f(e.payload));
}
