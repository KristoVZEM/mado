import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createRawSnippet } from 'svelte';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import Armazon from './Armazon.svelte';
import EpisodiosFicha from './lib/componentes/EpisodiosFicha.svelte';
import Destacados from './lib/componentes/Destacados.svelte';
import Ficha from './pantallas/Ficha.svelte';
import { escucharAtras, irAtras, quedaAtras } from './lib/atras.svelte.ts';
import { iniciarPantalla, pantalla, sobreImagen } from './lib/pantalla.svelte.ts';
import { abrir, irASeccion, nav } from './lib/navegacion.svelte.ts';
import { fuentes } from './lib/fuentes.ts';
import { recomendacionesDe } from './lib/recomendacionesApp.ts';
import { backendVacio, SERIE_FALSA } from './pruebas/datos.ts';
import { reiniciarTauri, responder } from './pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from './pruebas/vigilar.ts';

// `sistema.ts` lee el agente al cargarse, así que va antes que nada.
vi.hoisted(() => {
  Object.defineProperty(navigator, 'userAgent', {
    value: 'Mozilla/5.0 (Linux; Android 16; Pixel 8 Pro; wv) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36',
    configurable: true,
  });
});
const atras = vi.hoisted(() => ({ oyentes: [] as (() => void)[] }));
vi.mock('@tauri-apps/api/app', async (original) => ({
  ...(await original<object>()),
  onBackButtonPress: async (f: () => void) => {
    atras.oyentes.push(f);
    return { unregister: async () => void atras.oyentes.splice(atras.oyentes.indexOf(f), 1) };
  },
}));
// Con «reducir movimiento» el carrusel no pasa solo ni anima: happy-dom no sabe cancelar animaciones.
vi.stubGlobal('matchMedia', (q: string) => ({ matches: q.includes('reduce'), addEventListener() {}, removeEventListener() {} }));
vi.mock('./lib/recomendacionesApp.ts', () => ({ recomendacionesDe: vi.fn(async () => []) }));

const FICHA = { aid: SERIE_FALSA.aid, slug: SERIE_FALSA.slug, title: SERIE_FALSA.title };
const hijo = createRawSnippet(() => ({ render: () => '<p>Contenido</p>' }));

describe('Mado en un móvil', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    pantalla.movil = true;
    consola = vigilarConsola();
  });
  afterEach(() => {
    cleanup();
    pantalla.movil = false;
    pantalla.bajado = 0;
    consola.parar();
  });

  it('la píldora lleva cinco secciones, sin Ajustes; en una tablet están todas', async () => {
    render(Armazon, { children: hijo });
    const botones = () => within(screen.getByRole('navigation', { name: 'Secciones' })).getAllByRole('button').map((b) => b.getAttribute('aria-label'));
    expect(botones()).toEqual(['Inicio', 'Catálogo', 'Emisión', 'Biblioteca', 'Historial']);
    pantalla.movil = false;
    await asentar();
    expect(botones()).toEqual(['Inicio', 'Catálogo', 'Emisión', 'Biblioteca', 'Historial', 'Ajustes']);
    expect(consola.mensajes()).toEqual([]);
  });

  it('un menú sale como hoja, y se cierra con Atrás o tocando fuera', async () => {
    const alMarcarHasta = vi.fn();
    render(EpisodiosFicha, {
      aid: 1, titulo: 'Serie', total: 3, mostrados: [1, 2, 3], vistos: new Set([1]), progresoPorNumero: new Map(), principalNumero: 2,
      duracionMedia: 24, conCuenta: false, aviso: '', difuminar: true, alReproducir: vi.fn(), alDesmarcar: vi.fn(), alMarcarHasta,
    });
    const abrirMenu = () => fireEvent.click(screen.getByRole('button', { name: 'Opciones del episodio 2' }));
    await abrirMenu();
    await asentar();
    const hoja = screen.getByRole<HTMLDialogElement>('dialog', { name: 'Episodio 2' });
    expect(hoja.open).toBe(true);
    expect(quedaAtras()).toBe(true);
    irAtras();
    await asentar();
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(quedaAtras()).toBe(false);

    await abrirMenu();
    await fireEvent.click(screen.getByRole('dialog'));
    expect(screen.queryByRole('dialog')).toBeNull();

    await abrirMenu();
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Marcar como vistos hasta aquí' }));
    expect(alMarcarHasta).toHaveBeenCalledWith(2);
    expect(screen.queryByRole('dialog')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Opciones del episodio 1' }));
    expect(screen.getByRole('menuitem', { name: 'Marcar como no visto' })).toBeTruthy();
    expect(consola.mensajes()).toEqual([]);
  });

  it('la Ficha enseña una parte cada vez, con pestañas', async () => {
    vi.mocked(fuentes.episodios).mockResolvedValue({ title: FICHA.title, episodes: [{ id: 1, number: 1 }], synopsis: '', genres: ['Drama'], status: '', anio: 2026, malId: null });
    vi.mocked(recomendacionesDe).mockResolvedValue([{ anilistId: 9, titulo: 'Otra serie', portada: null }] as never);
    responder('vinculo_con_media', {
      vinculo: { aid: FICHA.aid, anilistId: 5, confianza: 1, origen: 'manual', actualizado: Date.now() },
      media: {
        anilistId: 5, malId: null, tituloRomaji: FICHA.title, tituloIngles: null, tituloNativo: null, sinopsis: null, generos: [], formato: 'TV', estudio: null,
        puntuacion: null, episodios: 1, estado: 'FINISHED', portada: null, banner: null, siguienteEp: null, siguienteEn: null, sinonimos: [], anio: 2026,
        duracion: 24, actualizado: Date.now(), relaciones: [],
      },
    });
    render(Ficha, { anime: FICHA });
    await asentar();
    expect(screen.getByText('Episodio 1')).toBeTruthy();
    expect(screen.queryByText('Otra serie')).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Recomendadas' }));
    expect(screen.getByText('Otra serie')).toBeTruthy();
    expect(screen.queryByText('Episodio 1')).toBeNull();
    expect(screen.getByRole('button', { name: 'Copiar enlace' })).toBeTruthy();
    expect(consola.mensajes()).toEqual([]);
  });

  it('en Inicio, deslizar cambia de serie y tocar la imagen abre su Ficha', async () => {
    const item = (aid: number, titulo: string) => ({ destacado: { aid, slug: String(aid), titulo, numero: null, anilistId: aid, banner: '' }, media: null }) as never;
    const alAbrirFicha = vi.fn();
    const { container } = render(Destacados, { items: [item(1, 'Uno'), item(2, 'Dos')], alContinuar: vi.fn(), alAbrirFicha });
    const zona = container.querySelector('.destacados')!;
    const imagen = () => container.querySelector('.tocar')!;
    await fireEvent.pointerDown(zona, { clientX: 300, clientY: 100 });
    await fireEvent.pointerUp(zona, { clientX: 180, clientY: 105 });
    await fireEvent.click(imagen());
    expect(alAbrirFicha).not.toHaveBeenCalled();
    expect(screen.getByRole('heading', { name: 'Dos' })).toBeTruthy();
    await fireEvent.pointerDown(zona, { clientX: 300, clientY: 100 });
    await fireEvent.pointerUp(zona, { clientX: 300, clientY: 100 });
    await fireEvent.click(imagen());
    expect(alAbrirFicha).toHaveBeenCalledWith(expect.objectContaining({ aid: 2 }));
    expect(screen.queryByRole('button', { name: 'Marcar como favorito' })).toBeNull();
    expect(screen.getByRole('button', { name: 'Guardar en tu biblioteca' }).textContent).toContain('Guardar');
  });

  it('Atrás va del Reproductor a la Ficha, de ahí a donde se estaba, a Inicio, y al final es del sistema', async () => {
    const parar = escucharAtras();
    await asentar();
    expect(atras.oyentes).toHaveLength(0);
    irASeccion('biblioteca');
    abrir({ tipo: 'ficha', anime: FICHA });
    abrir({ tipo: 'reproducir', anime: FICHA, numeros: [1], numero: 1, idioma: 'SUB' });
    await asentar();
    expect(atras.oyentes).toHaveLength(1);
    atras.oyentes[0]();
    expect(nav.superior?.tipo).toBe('ficha');
    atras.oyentes[0]();
    expect([nav.superior, nav.seccion]).toEqual([null, 'biblioteca']);
    atras.oyentes[0]();
    expect(nav.seccion).toBe('inicio');
    await asentar();
    expect(atras.oyentes).toHaveLength(0);
    parar();
  });

  it('las medidas de las barras del sistema llegan al documento', async () => {
    responder('pantalla_bordes', { arriba: 40, abajo: 24, teclado: false });
    const parar = iniciarPantalla();
    await asentar();
    const raiz = document.documentElement;
    expect(raiz.style.getPropertyValue('--borde-arriba')).toBe('40px');
    expect(raiz.hasAttribute('data-tactil')).toBe(true);
    window.dispatchEvent(new CustomEvent('mado:bordes', { detail: { arriba: 40, abajo: 0, teclado: true } }));
    expect(raiz.style.getPropertyValue('--borde-abajo')).toBe('0px');
    expect(raiz.hasAttribute('data-teclado')).toBe(true);
    pantalla.altoImagen = 500;
    expect(sobreImagen()).toBe(true);
    pantalla.bajado = 400;
    expect(sobreImagen()).toBe(false);
    pantalla.altoImagen = 0;
    parar();
    expect(raiz.hasAttribute('data-tactil')).toBe(false);
  });
});
