import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { open, save } from '@tauri-apps/plugin-dialog';
import { cancelar, importacion } from '../lib/importacion.svelte.ts';
import { backendConDatos } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, vigilarConsola } from '../pruebas/vigilar.ts';
import SeccionDatos from './SeccionDatos.svelte';
import SeccionImportar from './SeccionImportar.svelte';

// `sistema.ts` lee el agente al cargarse: va antes que nada.
vi.hoisted(() => {
  Object.defineProperty(navigator, 'userAgent', {
    value: 'Mozilla/5.0 (Linux; Android 16; Pixel 8 Pro; wv) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36',
    configurable: true,
  });
});

const COPIA = { ruta: '/cache/archivos/copia/copia.db', nombre: 'mado-2026-12-01.db' };
const LISTA = { total: 2, nuevos: 2, existentes: 0, invalidos: 0, actuales: 0 };
const pulsar = async (texto: string) => {
  await fireEvent.click(screen.getByText(texto, { selector: 'button' }));
  await asentar();
};

describe('copias y archivos en Android', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    backendConDatos();
    importacion.fase = { tipo: 'inicio' };
    vi.stubGlobal('location', { ...location, reload: vi.fn() });
    consola = vigilarConsola();
  });
  afterEach(() => {
    cleanup();
    consola.parar();
    vi.unstubAllGlobals();
    expect(vi.mocked(open)).not.toHaveBeenCalled();
    expect(vi.mocked(save)).not.toHaveBeenCalled();
  });

  it('exportar enseña el nombre con el que quedó, y cancelar no dice nada', async () => {
    render(SeccionDatos);
    await asentar();
    await pulsar('Exportar…');
    expect(screen.queryByRole('status')).toBeNull();
    responder('archivos_exportar', 'mado-2026-12-26 (1).db');
    await pulsar('Exportar…');
    expect(screen.getByRole('status').textContent).toBe('Copia guardada como mado-2026-12-26 (1).db');
    expect(llamadasA('exportar_copia')).toEqual([]);
    expect(consola.mensajes()).toEqual([]);
  });

  it('restaurar enseña el nombre original y borra la copia temporal al cancelar y al terminar', async () => {
    responder('archivos_elegir_copia', COPIA);
    responder('restaurar_copia', '/data/copias/antes-de-restaurar.db');
    render(SeccionDatos);
    await asentar();
    await pulsar('Elegir copia…');
    expect(screen.getByRole('alertdialog').textContent).toContain(COPIA.nombre);
    expect(screen.getByRole('alertdialog').textContent).not.toContain('/cache');
    await pulsar('Cancelar');
    expect(llamadasA('archivos_soltar')).toEqual([{ uso: 'copia' }]);
    await pulsar('Elegir copia…');
    await pulsar('Sí, restaurar');
    expect(llamadasA('restaurar_copia')).toEqual([{ ruta: COPIA.ruta }]);
    expect(llamadasA('archivos_soltar')).toHaveLength(2);
  });

  it('una copia que no sirve se explica y se borra', async () => {
    responder('archivos_elegir_copia', COPIA);
    responder('restaurar_copia', () => Promise.reject('La copia está dañada y no se puede restaurar.'));
    render(SeccionDatos);
    await asentar();
    await pulsar('Elegir copia…');
    await pulsar('Sí, restaurar');
    expect(screen.getByRole('alert').textContent).toContain('La copia está dañada');
    expect(llamadasA('archivos_soltar')).toEqual([{ uso: 'copia' }]);
  });

  it('las copias de la app se restauran desde su lista; sin ninguna, no hay lista', async () => {
    const { unmount } = render(SeccionDatos);
    await asentar();
    expect(screen.queryByText('Copias guardadas en la app')).toBeNull();
    unmount();
    responder('listar_respaldos', ['/data/copias/antes-de-restaurar.db', '/data/copias/mado-2026-12-20.db']);
    render(SeccionDatos);
    await asentar();
    await fireEvent.change(screen.getByRole('combobox', { name: 'Copias guardadas en la app' }), {
      target: { value: '/data/copias/mado-2026-12-20.db' },
    });
    await pulsar('Restaurar…');
    expect(screen.getByRole('alertdialog').textContent).toContain('20 dic 2026');
    await pulsar('Sí, restaurar');
    expect(llamadasA('restaurar_copia')).toEqual([{ ruta: '/data/copias/mado-2026-12-20.db' }]);
  });

  it('importar de Ukiku pide archivos y borra los temporales al cancelar y al terminar', async () => {
    responder('archivos_elegir_ukiku', '/cache/archivos/ukiku');
    responder('previsualizar_copia', { historial: null, siguiendo: LISTA, favoritos: null, ausentes: ['history', 'favs'] });
    responder('importar_copia', { historial: null, siguiendo: { nuevos: 2, actualizados: 0, invalidos: 0 }, favoritos: null, copia: null });
    render(SeccionImportar);
    await asentar();
    await pulsar('Elegir archivos…');
    expect(llamadasA('previsualizar_copia')).toEqual([{ carpeta: '/cache/archivos/ukiku' }]);
    expect(screen.getByText('No están en la copia (no se tocan): history, favs.')).toBeTruthy();
    expect(llamadasA('archivos_soltar')).toEqual([]);
    cancelar();
    await asentar();
    expect(llamadasA('archivos_soltar')).toEqual([{ uso: 'ukiku' }]);
    await pulsar('Elegir archivos…');
    await pulsar('Mezclar');
    expect(screen.getByRole('status').textContent).toContain('2 series nuevas');
    expect(llamadasA('archivos_soltar')).toHaveLength(2);
  });

  it('el registro de errores se guarda en un archivo', async () => {
    responder('archivos_guardar_registro', 'mado.log');
    render(SeccionDatos);
    await asentar();
    await fireEvent.click(document.getElementById('registros')!);
    await asentar();
    expect(screen.getByRole('status').textContent).toBe('Registro guardado como mado.log');
    expect(llamadasA('abrir_registros')).toEqual([]);
  });
});
