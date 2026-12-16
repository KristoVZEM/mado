import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { comprobarInternet } from './fuente.svelte.ts';
import { fuentesDescarga } from './fuentesDescarga.ts';
import { responder, type PeticionResolver } from './resolutorDescargas.ts';

/** Escucha las peticiones del motor y avisa a Rust de que ya puede pedir (saludo). */
export async function montarResolutor(): Promise<() => void> {
  const quitar = await listen<PeticionResolver>('descargas://resolver', async ({ payload }) => {
    const r = await responder(payload, {
      resolver: (s, n, i, pref) => fuentesDescarga.resolver(s, n, i, pref),
      hayInternet: comprobarInternet,
    });
    await invoke('descargas_entregar', {
      id: r.id,
      url: r.url ?? null,
      servidor: r.servidor ?? null,
      userAgent: r.userAgent ?? null,
      error: r.error ?? null,
    }).catch((e) => console.error('descargas_entregar:', e));
  });
  await invoke('descargas_resolutor_listo');
  return quitar;
}
