import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import type { EventoMpv, PropiedadObservada } from '../lib/eventosMpv.ts';
import { fuentes } from '../lib/fuentes.ts';
import { backendVacio, SERIE_FALSA } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';
import Reproductor from './Reproductor.svelte';

// `sistema.ts` lee el agente al cargarse, así que va antes que nada.
vi.hoisted(() => {
  Object.defineProperty(navigator, 'userAgent', {
    value: 'Mozilla/5.0 (Linux; Android 16; Pixel 8 Pro; wv) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36',
    configurable: true,
  });
});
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
const guardados = () => llamadasA('guardar_progreso') as { posicionS: number }[];

function esconder(oculta: boolean) {
  Object.defineProperty(document, 'hidden', { value: oculta, configurable: true });
  document.dispatchEvent(new Event('visibilitychange'));
}

async function abrirEpisodio() {
  const vista = render(Reproductor, { anime: SERIE_FALSA, numeros: [1, 2, 3], numero: 2, idioma: 'SUB' });
  await asentar();
  propiedad('duration', 1000);
  propiedad('time-pos', 120);
  await asentar();
  return vista;
}

describe('Reproductor en Android', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    vi.mocked(fuentes.resolver).mockReset().mockResolvedValue({
      url: 'https://hls.example/v.m3u8', headers: {}, userAgent: 'ua', servidor: 'HLS',
    });
    consola = vigilarConsola();
  });
  afterEach(() => {
    propiedad('flotante', false);
    Reflect.deleteProperty(document, 'hidden');
    cleanup();
    consola.parar();
  });

  it('deja el volumen y la pantalla completa al móvil', async () => {
    const { container, queryByRole } = await abrirEpisodio();
    expect(screen.getByRole('button', { name: 'Pausar' })).toBeTruthy();
    expect(queryByRole('slider', { name: 'Volumen' })).toBeNull();
    expect(queryByRole('button', { name: 'Silenciar' })).toBeNull();
    expect(container.textContent).not.toContain('⛶');
    expect(consola.mensajes()).toEqual([]);
  });

  it('en la ventana flotante solo se ve el vídeo, y al volver están los controles', async () => {
    const { container } = await abrirEpisodio();
    propiedad('flotante', true);
    await asentar();
    expect(container.querySelector('button')).toBeNull();
    propiedad('flotante', false);
    await asentar();
    expect(container.querySelector('footer')).not.toBeNull();
  });

  it('tocar la imagen enseña u oculta los controles, y no pausa', async () => {
    const { container } = await abrirEpisodio();
    propiedad('pause', false);
    await asentar();
    const controles = () => container.querySelector('.controles')!;
    expect(controles().classList.contains('ocultos')).toBe(false);
    vi.spyOn(screen.getByTestId('imagen'), 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 900, 400));
    const tocar = (x: number) => fireEvent.click(screen.getByTestId('imagen'), { clientX: x });
    await tocar(450);
    expect(controles().classList.contains('ocultos')).toBe(true);
    await tocar(450);
    expect(controles().classList.contains('ocultos')).toBe(false);
    expect(llamadasA('mpv_propiedad')).toEqual([]);
    // Dos toques en la derecha: un salto, y los controles se quedan como estaban.
    await tocar(850);
    await tocar(850);
    await asentar();
    expect(screen.getByRole('status').textContent).toContain('+10 s');
    expect(controles().classList.contains('ocultos')).toBe(false);
  });

  it('la velocidad se elige en el panel lateral, y Atrás lo cierra antes que el Reproductor', async () => {
    await abrirEpisodio();
    const { irAtras, quedaAtras } = await import('../lib/atras.svelte.ts');
    await fireEvent.click(screen.getByRole('button', { name: 'Velocidad de reproducción' }));
    expect(screen.getByRole('menu', { name: 'Velocidad' })).toBeTruthy();
    expect(quedaAtras()).toBe(true);
    irAtras();
    await asentar();
    expect(screen.queryByRole('menu')).toBeNull();
    expect(consola.mensajes()).toEqual([]);
  });

  it('al terminar, el botón del siguiente episodio sale una sola vez', async () => {
    await abrirEpisodio();
    propiedad('duration', 1440);
    propiedad('time-pos', 1435);
    await asentar();
    expect(screen.getAllByRole('button', { name: /^Siguiente episodio/ })).toHaveLength(1);
    propiedad('eof-reached', true);
    await asentar();
    expect(screen.getByText(/^Fin del episodio/)).toBeTruthy();
    expect(screen.getAllByRole('button', { name: /^Siguiente episodio/ })).toHaveLength(1);
  });

  it('guarda la posición cuando la app deja de verse', async () => {
    await abrirEpisodio();
    propiedad('time-pos', 123);
    await asentar();
    esconder(true);
    await asentar();
    expect(guardados().at(-1)).toMatchObject({ posicionS: 123 });
    const antes = guardados().length;
    esconder(false);
    await asentar();
    expect(guardados()).toHaveLength(antes);
  });

  it('si el móvil no puede con el vídeo, lo dice y no prueba otros servidores', async () => {
    const { container } = await abrirEpisodio();
    evento({ tipo: 'fin', motivo: 'formato' });
    await asentar();
    expect(container.querySelector('.error')?.textContent).toContain('no puede reproducir el formato');
    expect(fuentes.resolver).toHaveBeenCalledTimes(1);
  });
});
