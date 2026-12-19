import { afterEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import AvisoDescargas from './AvisoDescargas.svelte';
import { terminadas } from '../avisosDescargasApp.svelte.ts';
import { colaDescargas } from '../descargas.svelte.ts';
import { nav } from '../navegacion.svelte.ts';
import { asentar, reiniciarNavegacion } from '../../pruebas/vigilar.ts';

const ESTADO = { activa: null, pausada: false, motivoCola: null, streaming: false, cambio: 1 };

describe('AvisoDescargas', () => {
  afterEach(() => {
    colaDescargas.estado = { ...ESTADO };
    terminadas.n = null;
    reiniciarNavegacion();
  });

  it('con la cola parada por bloqueo, una tarjeta que lleva a Descargas', async () => {
    colaDescargas.estado = { ...ESTADO, motivoCola: 'bloqueo' };
    render(AvisoDescargas);
    await asentar();
    expect(screen.getByRole('alert').textContent).toContain('Descargas en pausa · Bloqueo');
    await fireEvent.click(screen.getByRole('button', { name: 'Ver descargas' }));
    expect(nav.seccion).toBe('descargas');
  });

  it('sin red no avisa: sigue sola', async () => {
    colaDescargas.estado = { ...ESTADO, motivoCola: 'sin_red' };
    render(AvisoDescargas);
    await asentar();
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('al terminar la racha, tarjeta con cuántos; se cierra con la ×', async () => {
    terminadas.n = 11;
    render(AvisoDescargas);
    await asentar();
    expect(screen.getByRole('status').textContent).toContain('11 episodios listos');
    await fireEvent.click(screen.getByRole('button', { name: 'Cerrar el aviso' }));
    await asentar();
    expect(screen.queryByRole('status')).toBeNull();
  });
});
