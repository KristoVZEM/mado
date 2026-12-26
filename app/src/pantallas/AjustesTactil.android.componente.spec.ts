import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, within } from '@testing-library/svelte';
import { ajustes } from '../lib/ajustes.svelte.ts';
import { irAtras, quedaAtras } from '../lib/atras.svelte.ts';
import { irACuentas, irASeccion, nav } from '../lib/navegacion.svelte.ts';
import { pantalla } from '../lib/pantalla.svelte.ts';
import { backendConDatos } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';
import Ajustes from './Ajustes.svelte';

// `sistema.ts` lee el agente al cargarse: va antes que nada.
vi.hoisted(() => {
  Object.defineProperty(navigator, 'userAgent', {
    value: 'Mozilla/5.0 (Linux; Android 16; Pixel 8 Pro; wv) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36',
    configurable: true,
  });
});

const INICIALES = { ...ajustes };
const titulo = () => screen.getByRole('heading', { level: 1 }).textContent;
const pulsar = async (nombre: string) => {
  await fireEvent.click(screen.getByRole('button', { name: nombre }));
  await asentar();
};
const guardados = () => llamadasA('guardar_ajuste');

describe('Ajustes en Android', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(async () => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendConDatos();
    Object.assign(ajustes, INICIALES);
    pantalla.movil = true;
    irASeccion('ajustes');
    consola = vigilarConsola();
  });
  afterEach(() => {
    cleanup();
    pantalla.movil = false;
    Object.assign(ajustes, INICIALES);
    expect(consola.mensajes()).toEqual([]);
    consola.parar();
  });
  const abrir = async () => {
    render(Ajustes);
    await asentar();
  };

  it('es una sola página sin pestañas, igual en una tablet; ahí solo se vuelve desde las páginas de dentro', async () => {
    await abrir();
    expect(screen.queryByRole('navigation', { name: 'Categorías de ajustes' })).toBeNull();
    expect(screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent)).toEqual([
      'Cuentas', 'Reproducción', 'Apariencia', 'Datos', 'Acerca de',
    ]);
    expect(screen.getByRole('button', { name: 'Volver' })).toBeTruthy();
    pantalla.movil = false;
    await asentar();
    expect(screen.queryByRole('navigation', { name: 'Categorías de ajustes' })).toBeNull();
    expect(screen.getAllByRole('heading', { level: 2 })).toHaveLength(5);
    expect(screen.queryByRole('button', { name: 'Volver' })).toBeNull();
    await pulsar('Más ajustes');
    await pulsar('Volver');
    expect(titulo()).toBe('Ajustes');
  });

  it('una opción enseña lo elegido, y su hoja lo cambia y lo guarda', async () => {
    await abrir();
    const fila = () => screen.getByRole('button', { name: 'Tema' });
    expect(fila().textContent).toContain('Oscuro');
    await pulsar('Tema');
    const hoja = within(screen.getByRole('dialog', { name: 'Tema' }));
    expect(hoja.getByRole('menuitemradio', { name: 'Oscuro' }).getAttribute('aria-checked')).toBe('true');
    await fireEvent.click(hoja.getByRole('menuitemradio', { name: 'Claro' }));
    await asentar();
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(fila().textContent).toContain('Claro');
    expect(guardados()).toEqual([{ clave: 'tema', valor: '1' }]);
  });

  it('un interruptor se cambia y se guarda', async () => {
    await abrir();
    const intro = screen.getByRole<HTMLInputElement>('switch', { name: 'Botón «Saltar intro»' });
    expect(intro.checked).toBe(false);
    await fireEvent.click(intro);
    expect(ajustes.aniskipActivo).toBe(true);
    expect(guardados()).toEqual([{ clave: 'aniskip_activo', valor: '1' }]);
  });

  it('Atrás cierra la hoja, luego cada página, y al final sale de Ajustes', async () => {
    await abrir();
    await pulsar('Más ajustes');
    await pulsar('Partes de Inicio');
    expect(titulo()).toBe('Partes de Inicio');
    await fireEvent.click(screen.getByRole('switch', { name: 'Pendientes' }));
    irAtras();
    await asentar();
    expect(titulo()).toBe('Más ajustes');
    expect(screen.getByRole('button', { name: 'Partes de Inicio' }).textContent).toContain('1 oculta');
    await pulsar('Salto corto');
    irAtras();
    await asentar();
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(titulo()).toBe('Más ajustes');
    await pulsar('Volver');
    expect(titulo()).toBe('Ajustes');
    expect(nav.seccion).toBe('ajustes');
    irAtras();
    expect(nav.seccion).toBe('inicio');
    expect(quedaAtras()).toBe(false);
  });

  it('un salto escrito a mano en el ordenador aparece en la lista y no se pierde', async () => {
    ajustes.saltoCorto = 12;
    await abrir();
    await pulsar('Más ajustes');
    await pulsar('Salto corto');
    expect(screen.getByRole('menuitemradio', { name: '12 s' }).getAttribute('aria-checked')).toBe('true');
    await fireEvent.click(screen.getByRole('menuitemradio', { name: '30 s' }));
    expect(guardados()).toEqual([{ clave: 'salto_corto', valor: '30' }]);
  });

  it('todos los ajustes que hay en el móvil siguen a mano', async () => {
    await abrir();
    const filas = () => [...screen.getAllByRole('button'), ...screen.getAllByRole('switch')]
      .map((b) => document.getElementById(b.getAttribute('aria-labelledby') ?? '')?.textContent).filter(Boolean);
    expect(filas()).toHaveLength(10);
    await pulsar('Más ajustes');
    expect(filas().sort()).toEqual([
      'Buscar actualizaciones al abrir', 'Difuminar episodios sin ver', 'Espera de conexión', 'Guardar registro de errores',
      'Limpiar imágenes de TMDB', 'Orden de los episodios', 'Partes de Inicio', 'Recordar el último servidor', 'Salto corto',
      'Salto largo', 'Tamaño de los pósters', 'Tamaño del vídeo',
    ]);
  });

  it('restaurar una copia guardada pide confirmar; salir de la página la descarta', async () => {
    responder('listar_respaldos', ['/data/copias/mado-2026-12-20.db']);
    responder('restaurar_copia', '/data/copias/antes-de-restaurar.db');
    vi.stubGlobal('location', { ...location, reload: vi.fn() });
    await abrir();
    await pulsar('Copias e importar');
    const elegir = async () => {
      await pulsar('Copias guardadas en la app');
      await fireEvent.click(screen.getByRole('menuitem'));
      await asentar();
    };
    await elegir();
    expect(screen.getByRole('alertdialog').textContent).toContain('20 dic 2026');
    expect(llamadasA('restaurar_copia')).toEqual([]);
    await pulsar('Volver');
    await pulsar('Copias e importar');
    expect(screen.queryByRole('alertdialog')).toBeNull();
    await elegir();
    await pulsar('Sí, restaurar');
    expect(llamadasA('restaurar_copia')).toEqual([{ ruta: '/data/copias/mado-2026-12-20.db' }]);
    expect(screen.getByRole('status').textContent).toContain('Copia restaurada');
    vi.unstubAllGlobals();
  });

  it('exportar y el registro cuentan cómo quedaron, y el aviso no pasa a otra página', async () => {
    responder('archivos_exportar', 'mado-2026-12-26.db');
    responder('archivos_guardar_registro', 'mado.log');
    await abrir();
    await pulsar('Copias e importar');
    await pulsar('Exportar una copia');
    expect(screen.getByRole('status').textContent).toBe('Copia guardada como mado-2026-12-26.db');
    await pulsar('Volver');
    expect(screen.queryByRole('status')).toBeNull();
    await pulsar('Más ajustes');
    await pulsar('Guardar registro de errores');
    expect(screen.getByRole('status').textContent).toBe('Registro guardado como mado.log');
  });

  it('al volver de AniList se abre su página, esté Ajustes abierto o no, y se puede volver', async () => {
    irACuentas();
    await abrir();
    expect(titulo()).toBe('AniList');
    await pulsar('Volver');
    expect(titulo()).toBe('Ajustes');
    await pulsar('Más ajustes');
    irACuentas();
    await asentar();
    expect(titulo()).toBe('AniList');
    irACuentas(); // ya estaba en ella: no se apila otra vez
    await asentar();
    await pulsar('Volver');
    expect(titulo()).toBe('Ajustes');
  });

  it('las cuentas y la importación abren su página', async () => {
    await abrir();
    expect(screen.getByRole('button', { name: 'AniList' }).textContent).toContain('Sin conectar');
    await pulsar('AniList');
    expect(screen.getByRole('button', { name: 'Conectar con AniList' })).toBeTruthy();
    expect(screen.getByLabelText('Token').closest('details')!.open).toBe(false);
    await pulsar('Volver');
    await pulsar('TMDB');
    expect(screen.getByLabelText('Clave')).toBeTruthy();
    await pulsar('Volver');
    await pulsar('Copias e importar');
    await pulsar('Importar de Ukiku');
    expect(screen.getByRole('button', { name: 'Elegir archivos…' })).toBeTruthy();
  });
});
