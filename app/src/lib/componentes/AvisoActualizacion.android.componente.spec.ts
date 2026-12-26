import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { check } from '@tauri-apps/plugin-updater';
import { actualizacion, buscarActualizacion } from '../actualizacion.svelte.ts';
import { backendVacio } from '../../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../../pruebas/tauriFalso.ts';
import { asentar } from '../../pruebas/vigilar.ts';
import AvisoActualizacion from './AvisoActualizacion.svelte';

// `sistema.ts` lee el agente al cargarse: va antes que nada.
vi.hoisted(() => {
  Object.defineProperty(navigator, 'userAgent', {
    value: 'Mozilla/5.0 (Linux; Android 16; Pixel 8 Pro; wv) AppleWebKit/537.36 Chrome/143.0.0.0 Mobile Safari/537.36',
    configurable: true,
  });
});

const pulsar = async (nombre: string) => {
  await fireEvent.click(screen.getByRole('button', { name: nombre }));
  await asentar();
};

describe('actualizar en Android', () => {
  beforeEach(async () => {
    reiniciarTauri();
    backendVacio();
    Object.assign(actualizacion, { estado: 'inactivo', version: '', porcentaje: null, descartado: false, mensaje: '', notas: null });
    responder('actualizacion_buscar', { version: '0.23.0', body: '- Algo nuevo.' });
    responder('actualizacion_descargar', (a: unknown) => {
      const { avance } = a as { avance: { onmessage: (e: unknown) => void } };
      avance.onmessage({ event: 'Started', data: { contentLength: 200 } });
      avance.onmessage({ event: 'Progress', data: { chunkLength: 50 } });
      return null;
    });
    await buscarActualizacion(false);
    render(AvisoActualizacion);
  });
  afterEach(() => {
    cleanup();
    expect(vi.mocked(check)).not.toHaveBeenCalled();
    expect(llamadasA('reiniciar')).toEqual([]);
  });

  it('si se cancela en el sistema, se puede instalar sin volver a descargar o dejarlo para luego', async () => {
    responder('actualizacion_instalar', false);
    expect(screen.getByRole('status').textContent).toContain('Mado 0.23.0 está lista');
    await pulsar('Actualizar');
    expect(actualizacion.porcentaje).toBe(25);
    expect(screen.getByRole('status').textContent).toContain('Android te pedirá permiso y cerrará Mado');
    await pulsar('Instalar');
    expect(llamadasA('actualizacion_descargar')).toHaveLength(1);
    expect(llamadasA('actualizacion_instalar')).toHaveLength(2);
    await pulsar('Más tarde');
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('si Android no contesta, el botón sigue disponible', async () => {
    responder('actualizacion_instalar', () => new Promise(() => {}));
    await pulsar('Actualizar');
    expect(screen.getByRole('button', { name: 'Instalar' })).toBeTruthy();
  });

  it('una firma incorrecta no llega al instalador, y reintentar descarga otra vez', async () => {
    responder('actualizacion_descargar', () => Promise.reject('la firma no es correcta'));
    await pulsar('Actualizar');
    expect(screen.getByRole('alert').textContent).toContain('No se pudo actualizar');
    expect(llamadasA('actualizacion_instalar')).toEqual([]);
    await pulsar('Reintentar');
    expect(llamadasA('actualizacion_descargar')).toHaveLength(2);
  });

  it('si falla la instalación, reintentar descarga otra vez', async () => {
    responder('actualizacion_instalar', () => Promise.reject('Android no la instaló'));
    await pulsar('Actualizar');
    await pulsar('Reintentar');
    expect(llamadasA('actualizacion_descargar')).toHaveLength(2);
  });
});
