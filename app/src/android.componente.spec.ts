import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, within } from '@testing-library/svelte';
import { fuentes } from './lib/fuentes.ts';
import { abrir, cerrarSuperior } from './lib/navegacion.svelte.ts';
import { backendConDatos, SERIE_FALSA } from './pruebas/datos.ts';
import { llamadasA, reiniciarTauri } from './pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from './pruebas/vigilar.ts';
import App from './App.svelte';

// La app entera con el agente del WebView de Android. `sistema.ts` lo lee al cargarse, así que va antes que nada.
vi.hoisted(() => {
  Object.defineProperty(navigator, 'userAgent', {
    value: 'Mozilla/5.0 (Linux; Android 16; Pixel 8 Pro; wv) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36',
    configurable: true,
  });
});
// Se crea al cargarse con el cliente de red real, que en las pruebas no existe.
vi.mock('./lib/fuentesDescarga.ts', () => ({ fuentesDescarga: {} }));
const ventana = vi.hoisted(() => ({ pedida: 0 }));
vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: () => {
    ventana.pedida++;
    return {};
  },
}));

/** Comandos que en Android no existen: llamarlos sería un error en el móvil. */
const SOLO_ESCRITORIO = ['bandeja_visible', 'abrir_registros', 'reiniciar', 'descargas_listar', 'descargas_resolutor_listo'];

describe('Mado en Android', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendConDatos();
    consola = vigilarConsola();
  });
  afterEach(() => {
    cleanup();
    consola.parar();
  });

  it('arranca sin pedir nada que solo exista en escritorio', async () => {
    render(App);
    await asentar();
    expect(SOLO_ESCRITORIO.filter((c) => llamadasA(c).length > 0)).toEqual([]);
    expect(ventana.pedida).toBe(0);
    expect(consola.mensajes()).toEqual([]);
  });

  it('esconde las barras del sistema al ver un episodio y las devuelve al salir, no al pasar al siguiente', async () => {
    vi.mocked(fuentes.resolver).mockResolvedValue({
      url: 'https://hls.example/v.m3u8', headers: {}, userAgent: 'ua', servidor: 'HLS',
    });
    const verEpisodio = (numero: number) =>
      abrir({ tipo: 'reproducir', anime: SERIE_FALSA, numeros: [1, 2, 3], numero, idioma: 'SUB' });
    render(App);
    await asentar();
    expect(llamadasA('pantalla_video')).toEqual([]);
    verEpisodio(1);
    await asentar();
    verEpisodio(2);
    await asentar();
    expect(llamadasA('pantalla_video')).toEqual([{ activa: true }]);
    cerrarSuperior();
    await asentar();
    expect(llamadasA('pantalla_video')).toEqual([{ activa: true }, { activa: false }]);
  });

  it('no enseña Descargas ni los ajustes que no hacen nada en el móvil', async () => {
    const { getByRole, queryByText, findByRole } = render(App);
    await asentar();
    const secciones = within(getByRole('navigation', { name: 'Secciones' }));
    expect(secciones.queryByRole('button', { name: 'Descargas' })).toBeNull();
    await fireEvent.click(secciones.getByRole('button', { name: 'Ajustes' }));
    const categorias = within(await findByRole('navigation', { name: 'Categorías de ajustes' }));
    expect(categorias.getAllByRole('button').map((b) => b.textContent?.trim())).toEqual([
      'Reproducción', 'Apariencia', 'Datos y red', 'Cuentas',
    ]);
    expect(queryByText('Decodificación por hardware')).toBeNull();
    await fireEvent.click(categorias.getByRole('button', { name: 'Datos y red' }));
    for (const t of ['Restaurar una copia', 'Actualizaciones', 'Registro de errores', 'Importar copia de Ukiku']) {
      expect(queryByText(t), t).toBeNull();
    }
    expect(queryByText('Copia automática')).not.toBeNull();
  });
});
