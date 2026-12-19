import { invoke } from '@tauri-apps/api/core';
import { crearFuentes } from '../../../core/src/index.ts';
import { http } from './fuentes.ts';

/**
 * Descargas: misma cola y misma pausa que todo, con prioridad baja (como las tareas de fondo), pero con MP4Upload, que
 * la fachada de fondo no tiene. Solo la usa `resolutorDescargasApp.ts` (lo vigila la guarda de fachadas en `lib/`).
 */
export const fuentesDescarga = crearFuentes({
  http: http.conPrioridad('baja'),
  capturarStream: (embedUrl) =>
    invoke<string>('resolve_webview', { server: 'mp4upload', url: embedUrl, timeoutMs: 20_000, visible: false }),
});
