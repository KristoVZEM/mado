import { invoke } from '@tauri-apps/api/core';
import { fetch as fetchDeTauri } from '@tauri-apps/plugin-http';
import { createHttp, crearFuentes } from '../../../core/src/index.ts';
import { ajustes } from './ajustes.svelte.ts';
import { conTopeDeConexion } from './conexion.ts';
import { esperaMs } from './datosAjustes.ts';

/**
 * Las peticiones a la fuente salen por Rust (plugin-http), sin CORS, y comparten UN cliente, con pausa mínima entre
 * las que van al mismo servidor (cortesía con la fuente). MP4Upload se resuelve cargando el embed en un WebView oculto (comando `resolve_webview`).
 */
export const http = createHttp({
  // Con tope de conexión: si el proveedor bloquea la fuente, cada intento falla en segundos (ver `conexion.ts`).
  fetch: conTopeDeConexion(fetchDeTauri),
  // La espera se lee en cada petición: cambiarla en Ajustes vale desde la siguiente.
  timeoutMs: () => esperaMs(ajustes.espera),
  // Con el primer intento sin conexión de algo que pidió el usuario, se pregunta ya a AniList, mientras siguen los
  // reintentos: el aviso de bloqueo sale en segundos. Las tareas de fondo no avisan. Importación diferida porque
  // `fuente.svelte.ts` usa este módulo.
  alFallarIntento: (e, prioridad) => {
    if (prioridad === 'alta') void import('./fuente.svelte.ts').then((m) => m.sospecharBloqueo(e));
  },
});

/** Lo que el usuario acaba de pedir (abrir una serie, reproducir, buscar): prioridad alta en la cola. */
export const fuentes = crearFuentes({
  http,
  capturarStream: (embedUrl) =>
    invoke<string>('resolve_webview', {
      server: 'mp4upload',
      url: embedUrl,
      timeoutMs: 20_000,
      visible: false,
    }),
});

/**
 * Tareas de fondo (las populares de Inicio, los avisos de episodios nuevos, preparar el episodio siguiente): misma cola y misma pausa, pero prioridad baja,
 * para que nunca hagan esperar a lo que el usuario acaba de abrir. Sin MP4Upload: no se abre un WebView de fondo.
 */
export const fuentesFondo = crearFuentes({ http: http.conPrioridad('baja') });
