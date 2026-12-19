import { beforeEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import MenuDescargar from './MenuDescargar.svelte';
import { backendVacio } from '../../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../../pruebas/tauriFalso.ts';
import { asentar } from '../../pruebas/vigilar.ts';

const SERIE = { aid: 9, slug: 'frieren', titulo: 'Frieren' };
const props = (extra: Record<string, unknown> = {}) => ({
  serie: SERIE,
  numeros: [1, 2, 3, 4],
  yaEstan: new Set([2]),
  idioma: 'SUB' as const,
  duracionMin: 24,
  ...extra,
});
const abrirMenu = async () => {
  await fireEvent.click(screen.getByRole('button', { name: 'Descargar ▾' }));
  await asentar();
};

describe('MenuDescargar', () => {
  beforeEach(() => {
    reiniciarTauri();
    backendVacio();
    responder('descargas_encolar', ({ numeros }: { numeros: number[] }) => numeros.length);
  });

  it('«Todo» cuenta lo que falta, con un tope de tamaño, y lo encola en el idioma de la serie', async () => {
    render(MenuDescargar, props());
    await abrirMenu();
    expect(screen.getByRole('button', { name: /^Todo/ }).textContent).toContain('3 ep · hasta 1008 MB');
    await fireEvent.click(screen.getByRole('button', { name: 'Descargar' }));
    await asentar();
    expect(llamadasA('descargas_encolar')).toEqual([
      { aid: 9, numeros: [1, 3, 4], idioma: 'SUB', slug: 'frieren', titulo: 'Frieren', reemplazar: false },
    ]);
    expect(screen.getByRole('status').textContent).toBe('3 ep en la cola');
  });

  it('«Desde N» encola ese y los posteriores en el idioma elegido; sin duración, solo el número', async () => {
    render(MenuDescargar, props({ duracionMin: null }));
    await abrirMenu();
    await fireEvent.input(screen.getByLabelText('Desde el episodio'), { target: { value: '3' } });
    await fireEvent.click(screen.getByRole('button', { name: 'DUB' }));
    await asentar();
    expect(screen.getByRole('dialog').textContent).toContain('2 ep');
    expect(screen.getByRole('dialog').textContent).not.toContain('hasta');
    await fireEvent.click(screen.getByRole('button', { name: 'Descargar' }));
    await asentar();
    expect(llamadasA('descargas_encolar')).toEqual([
      { aid: 9, numeros: [3, 4], idioma: 'DUB', slug: 'frieren', titulo: 'Frieren', reemplazar: false },
    ]);
  });

  it('si ya hay descargas en el otro idioma, pide reemplazarlas y repite con reemplazar', async () => {
    let primera = true;
    responder('descargas_encolar', ({ numeros }: { numeros: number[] }) => {
      if (primera) {
        primera = false;
        throw 'otro_idioma';
      }
      return numeros.length;
    });
    render(MenuDescargar, props());
    await abrirMenu();
    await fireEvent.click(screen.getByRole('button', { name: 'Descargar' }));
    await asentar();
    expect(screen.getByRole('dialog').textContent).toContain('Ya hay episodios en DUB');
    await fireEvent.click(screen.getByRole('button', { name: 'Reemplazar' }));
    await asentar();
    expect((llamadasA('descargas_encolar')[1] as { reemplazar: boolean }).reemplazar).toBe(true);
  });

  it('con todo ya en la cola, «Descargar» queda deshabilitado', async () => {
    render(MenuDescargar, props({ yaEstan: new Set([1, 2, 3, 4]) }));
    await abrirMenu();
    expect((screen.getByRole('button', { name: 'Descargar' }) as HTMLButtonElement).disabled).toBe(true);
  });
});
