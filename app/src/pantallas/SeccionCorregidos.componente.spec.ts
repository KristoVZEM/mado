import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import SeccionCorregidos from './SeccionCorregidos.svelte';
import { sync } from '../lib/sync.svelte.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, vigilarConsola } from '../pruebas/vigilar.ts';

const FILA = {
  aid: 1, titulo: 'Bokura no', antes: { anilistId: 2, titulo: 'Bokura no Hero' }, despues: { anilistId: 1690, titulo: 'Bokurano' },
  en: Date.UTC(2026, 10, 30),
};
const conLista = () =>
  responder('leer_ajuste', ({ clave }: { clave: string }) => (clave === 'vinculos_corregidos' ? JSON.stringify([FILA]) : null));

describe('SeccionCorregidos', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    backendVacio();
    sync.cuenta = null;
    consola = vigilarConsola();
  });
  afterEach(() => {
    expect(consola.mensajes()).toEqual([]);
    consola.parar();
  });

  it('sin correcciones no enseña nada', async () => {
    const { container } = render(SeccionCorregidos);
    await asentar();
    expect(container.textContent?.trim()).toBe('');
  });

  it('enseña cada corrección (serie, antes → después) y la borra con «Borrar la lista»', async () => {
    conLista();
    render(SeccionCorregidos);
    await asentar();
    expect(screen.getByRole('heading', { name: 'Vínculos corregidos' })).toBeTruthy();
    expect(screen.getByText('Bokura no')).toBeTruthy();
    expect(screen.getByText('Bokura no Hero → Bokurano')).toBeTruthy();
    expect(screen.queryByText(/revísalas en AniList/)).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Borrar la lista' }));
    await asentar();
    expect(llamadasA('guardar_ajuste')).toContainEqual({ clave: 'vinculos_corregidos', valor: '[]' });
    expect(screen.queryByText('Bokura no')).toBeNull();
  });

  it('con cuenta de AniList avisa de revisar las obras anteriores', async () => {
    conLista();
    sync.cuenta = { nombre: 'x', ultimaSync: 1 } as unknown as typeof sync.cuenta;
    render(SeccionCorregidos);
    await asentar();
    expect(screen.getByText(/revísalas en AniList/)).toBeTruthy();
  });
});
