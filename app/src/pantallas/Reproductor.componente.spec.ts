import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render } from '@testing-library/svelte';
import { SinServidor, type Playable } from '../../../core/src/index.ts';
import type { EventoMpv, PropiedadObservada } from '../lib/eventosMpv.ts';
import { fuentes, fuentesFondo } from '../lib/fuentes.ts';
import { preparado } from '../lib/preparadoApp.ts';
import { backendVacio, SERIE_FALSA } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';
import Reproductor from './Reproductor.svelte';

// El reproductor se escucha una sola vez por sesión, así que el puente dura lo que dura el archivo.
const puente = vi.hoisted(() => ({ emitir: (_: { payload: unknown }) => {} }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: async (_nombre: string, f: (e: { payload: unknown }) => void) => {
    puente.emitir = f;
    return () => {};
  },
}));

const evento = (payload: EventoMpv) => puente.emitir({ payload });
const propiedad = (nombre: PropiedadObservada, valor: number | boolean) => evento({ tipo: 'propiedad', nombre, valor });
const de = (servidor: string): Playable => ({
  url: `https://${servidor.toLowerCase()}.example/v.m3u8`, headers: {}, userAgent: 'ua', servidor,
});
const cargas = () => llamadasA('mpv_cargar') as { url: string; inicio: number | null }[];
const guardados = () => llamadasA('guardar_progreso') as { posicionS: number }[];

async function abrirEpisodio() {
  const vista = render(Reproductor, { anime: SERIE_FALSA, numeros: [1, 2, 3], numero: 2, idioma: 'SUB' });
  await asentar();
  propiedad('duration', 1000);
  propiedad('time-pos', 120);
  await asentar();
  return vista;
}

describe('Reproductor', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(async () => {
    // Vive fuera de la pantalla: se vacía lo que dejara preparado la prueba anterior.
    await preparado.tomar(SERIE_FALSA.slug, 3, 'SUB', undefined);
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    vi.mocked(fuentes.resolver).mockReset().mockResolvedValue(de('HLS'));
    vi.mocked(fuentesFondo.resolver).mockReset().mockResolvedValue(de('Listo'));
    consola = vigilarConsola();
  });
  afterEach(() => {
    cleanup();
    consola.parar();
  });

  it('mientras se prepara el vídeo se ve el logo, y se puede volver', async () => {
    let entregar!: (p: Playable) => void;
    vi.mocked(fuentes.resolver).mockReturnValue(new Promise((r) => (entregar = r)));
    const { container, getByRole, queryByRole } = render(Reproductor, { anime: SERIE_FALSA, numeros: [1, 2, 3], numero: 2, idioma: 'SUB' });
    await asentar();
    expect(getByRole('status', { name: 'Cargando el episodio' })).toBeTruthy();
    expect(getByRole('button', { name: 'Volver' })).toBeTruthy();
    expect(container.textContent).not.toContain('Resolviendo');
    // El vídeo ya está pedido, pero aún no se ve nada: sigue el logo y no los controles.
    entregar(de('HLS'));
    await asentar();
    expect(getByRole('status', { name: 'Cargando el episodio' })).toBeTruthy();
    expect(container.querySelector('footer')).toBeNull();
    propiedad('duration', 1000);
    await asentar();
    expect(queryByRole('status', { name: 'Cargando el episodio' })).toBeNull();
    expect(container.querySelector('footer')).not.toBeNull();
  });

  it('retoma en el segundo guardado', async () => {
    responder('progreso_de', 300);
    await abrirEpisodio();
    expect(cargas()).toMatchObject([{ url: 'https://hls.example/v.m3u8', inicio: 300 }]);
    expect(consola.mensajes()).toEqual([]);
  });

  it('al pausar guarda la posición', async () => {
    await abrirEpisodio();
    propiedad('pause', true);
    await asentar();
    expect(guardados().at(-1)).toMatchObject({ posicionS: 120 });
  });

  it('al 85 % marca el episodio como visto una sola vez y deja de guardar', async () => {
    await abrirEpisodio();
    const antes = guardados().length;
    propiedad('time-pos', 850);
    await asentar();
    propiedad('time-pos', 900);
    propiedad('pause', true);
    await asentar();
    expect(llamadasA('marcar_visto')).toHaveLength(1);
    expect(guardados()).toHaveLength(antes);
  });

  it('si el servidor falla, sigue con otro en el mismo segundo', async () => {
    const { container } = await abrirEpisodio();
    vi.mocked(fuentes.resolver).mockResolvedValue(de('MP4Upload'));
    evento({ tipo: 'fin', motivo: 'error' });
    await asentar();
    expect(vi.mocked(fuentes.resolver).mock.lastCall?.[4]).toEqual(['HLS']);
    expect(cargas().at(-1)).toMatchObject({ url: 'https://mp4upload.example/v.m3u8', inicio: 120 });
    expect(container.textContent).toContain('Reproduciendo desde MP4Upload.');
  });

  it('cerca del final prepara el siguiente, y al pasar a él no lo vuelve a buscar', async () => {
    await abrirEpisodio();
    expect(fuentesFondo.resolver).not.toHaveBeenCalled();
    propiedad('time-pos', 900);
    propiedad('time-pos', 901);
    await asentar();
    expect(vi.mocked(fuentesFondo.resolver).mock.calls).toEqual([[SERIE_FALSA.slug, 3, 'SUB']]);
    cleanup();
    vi.mocked(fuentes.resolver).mockClear();
    render(Reproductor, { anime: SERIE_FALSA, numeros: [1, 2, 3], numero: 3, idioma: 'SUB' });
    await asentar();
    expect(fuentes.resolver).not.toHaveBeenCalled();
    expect(cargas().at(-1)).toMatchObject({ url: 'https://listo.example/v.m3u8' });
  });

  it('en el último episodio no prepara nada', async () => {
    render(Reproductor, { anime: SERIE_FALSA, numeros: [1, 2, 3], numero: 3, idioma: 'SUB' });
    await asentar();
    propiedad('duration', 1000);
    propiedad('time-pos', 900);
    await asentar();
    expect(fuentesFondo.resolver).not.toHaveBeenCalled();
  });

  it('si no queda ningún servidor, lo dice', async () => {
    const { container } = await abrirEpisodio();
    vi.mocked(fuentes.resolver).mockRejectedValue(new SinServidor('ninguno'));
    evento({ tipo: 'fin', motivo: 'error' });
    await asentar();
    expect(container.querySelector('.error')?.textContent).toContain('no hay otro disponible');
  });
});
