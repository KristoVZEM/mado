import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { nav } from '../lib/navegacion.svelte.ts';
import { sync } from '../lib/sync.svelte.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';
import SeccionAnilist from './SeccionAnilist.svelte';

const CUENTA = { usuarioId: 42, nombre: 'ana', ultimaSync: 1000 };
const AVANCE = { total: 244, hechas: 80, anadidas: 75, noAnadidas: 5 };

describe('Cuentas: traer la lista de AniList', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    responder('leer_cuenta', CUENTA);
    Object.assign(sync, { cuenta: CUENTA, fase: 'reposo', mensaje: '', plan: null, importacion: null, noAnadidas: [], porBuscar: null });
    consola = vigilarConsola();
  });
  afterEach(() => {
    expect(consola.mensajes()).toEqual([]);
    consola.parar();
    Object.assign(sync, { cuenta: null, fase: 'reposo', plan: null, importacion: null, noAnadidas: [], porBuscar: null });
  });

  it('en marcha enseña el avance, sin anunciarlo a cada paso', async () => {
    sync.importacion = { ...AVANCE, fin: null };
    render(SeccionAnilist);
    await asentar();
    expect(screen.getByText('Trayendo tu lista: 80 de 244.')).toBeTruthy();
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('al terminar anuncia cuántas se añadieron', async () => {
    sync.importacion = { ...AVANCE, hechas: 244, anadidas: 230, fin: 'completa' };
    render(SeccionAnilist);
    await asentar();
    expect(screen.getByRole('status').textContent).toBe('Se añadieron 230 series.');
    expect(screen.queryByRole('button', { name: 'Ver cuáles' })).toBeNull();
  });

  it('«Ver cuáles» las enseña aunque se haya cerrado Mado, y pulsar una la busca en el Catálogo', async () => {
    responder('importacion_no_anadidas', [{ anilistId: 1, titulo: 'Trigun' }, { anilistId: 2, titulo: 'Monster' }]);
    render(SeccionAnilist);
    await asentar();
    expect(screen.getByText('2 series de tu lista no se añadieron.')).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Trigun' })).toBeNull();
    const ver = screen.getByRole('button', { name: 'Ver cuáles' });
    expect(ver.getAttribute('aria-expanded')).toBe('false');
    await fireEvent.click(ver);
    await fireEvent.click(screen.getByRole('button', { name: 'Trigun' }));
    expect([nav.seccion, nav.catalogo.texto, nav.catalogo.pendiente]).toEqual(['catalogo', 'Trigun', true]);
  });

  it('la vista previa dice cuántas se buscarán, y calla si no falta ninguna', async () => {
    Object.assign(sync, { fase: 'vista-previa', plan: { subir: [], bajar: [], conflictos: 0 }, porBuscar: 244 });
    render(SeccionAnilist);
    await asentar();
    expect(screen.getByText('Se buscarán 244 series de tu lista que no están en este equipo.')).toBeTruthy();
    sync.porBuscar = 0;
    await asentar();
    expect(screen.queryByText(/Se buscar/)).toBeNull();
  });

  it('sin cuenta no enseña nada de esto', async () => {
    responder('leer_cuenta', null);
    responder('importacion_no_anadidas', [{ anilistId: 1, titulo: 'Trigun' }]);
    render(SeccionAnilist);
    await asentar();
    expect(screen.queryByText(/no se añad/)).toBeNull();
  });
});
