import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { nav } from '../lib/navegacion.svelte.ts';
import { atenderAutorizacion, sync } from '../lib/sync.svelte.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';
import Ajustes from './Ajustes.svelte';
import SeccionAnilist from './SeccionAnilist.svelte';

const eventos = vi.hoisted(() => new Map<string, () => void>());
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (nombre: string, f: () => void) => {
    eventos.set(nombre, f);
    return () => eventos.delete(nombre);
  }),
}));
const anilist = vi.hoisted(() => ({ falla: false }));
vi.mock('../../../core/src/index.ts', async (original) => ({
  ...(await original<object>()),
  obtenerUsuario: vi.fn(async () => {
    if (anilist.falla) throw new Error('sin red');
    return { id: 42, nombre: 'ana' };
  }),
  listaUsuario: vi.fn(async () => []),
}));

const boton = () => screen.getByRole('button', { name: 'Conectar con AniList' });
const reserva = () => screen.getByText('¿No vuelve a Mado? Conectar con un token').closest('details')!;

describe('conectar AniList con un botón', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  /** Mensajes de consola que la prueba espera: los fallos se registran. */
  let esperados: number;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    eventos.clear();
    anilist.falla = false;
    esperados = 0;
    Object.assign(sync, { cuenta: null, fase: 'reposo', mensaje: '', plan: null });
    responder('anilist_autorizar', null);
    responder('anilist_retorno', null);
    // La cuenta existe desde que se guarda, como en la base.
    responder('guardar_cuenta', () => void responder('leer_cuenta', { usuarioId: 42, nombre: 'ana', ultimaSync: null }));
    consola = vigilarConsola();
  });
  afterEach(() => {
    expect(consola.mensajes()).toHaveLength(esperados);
    consola.parar();
  });

  it('el botón abre el navegador y sigue disponible por si se cierra sin autorizar', async () => {
    render(SeccionAnilist);
    await asentar();
    await fireEvent.click(boton());
    await asentar();
    expect(llamadasA('anilist_autorizar')).toHaveLength(1);
    expect(screen.getByRole('status').textContent).toMatch(/navegador/);
    expect((boton() as HTMLButtonElement).disabled).toBe(false);
    expect(reserva().open).toBe(false);
  });

  it('si no se puede abrir el navegador, lo dice y despliega la conexión con token', async () => {
    esperados = 1;
    responder('anilist_autorizar', () => Promise.reject('no se encontró un navegador'));
    render(SeccionAnilist);
    await asentar();
    await fireEvent.click(boton());
    await asentar();
    expect(screen.getByRole('alert').textContent).toMatch(/no se encontró un navegador/);
    expect(reserva().open).toBe(true);
  });

  it('al volver con Mado abierto, lleva a Cuentas con la vista previa, sin subir nada', async () => {
    render(Ajustes);
    await atenderAutorizacion();
    await asentar();
    expect(sync.cuenta).toBeNull();
    responder('anilist_retorno', { error: null });
    eventos.get('anilist-retorno')!();
    await asentar();
    expect(screen.getByRole('button', { name: 'Cuentas' }).getAttribute('aria-current')).toBe('page');
    expect(screen.getByText('Conectada como ana')).toBeTruthy();
    expect(screen.getByRole('group', { name: /Vista previa/ })).toBeTruthy();
    expect(llamadasA('marcar_sincronizada')).toHaveLength(0);
  });

  it('si Mado estaba cerrado, recoge al arrancar lo que ya había llegado', async () => {
    responder('anilist_retorno', { error: null });
    await atenderAutorizacion();
    expect(sync.cuenta?.nombre).toBe('ana');
    expect(nav.seccion).toBe('ajustes');
    render(Ajustes);
    await asentar();
    expect(screen.getByRole('group', { name: /Vista previa/ })).toBeTruthy();
  });

  it('si AniList no autorizó, lo dice y no toca la cuenta', async () => {
    responder('anilist_retorno', { error: 'AniList no autorizó la conexión.' });
    await atenderAutorizacion();
    render(Ajustes);
    await asentar();
    expect(screen.getByRole('alert').textContent).toBe('AniList no autorizó la conexión.');
    expect(llamadasA('guardar_cuenta')).toHaveLength(0);
    expect(llamadasA('borrar_token_anilist')).toHaveLength(0);
  });

  it('si falla la comprobación de la cuenta, no queda el token guardado', async () => {
    esperados = 1;
    anilist.falla = true;
    responder('anilist_retorno', { error: null });
    await atenderAutorizacion();
    expect(sync.fase).toBe('error');
    expect(sync.cuenta).toBeNull();
    expect(llamadasA('borrar_token_anilist')).toHaveLength(1);
  });

  it('no saca del Reproductor', async () => {
    const viendo = { tipo: 'reproducir', anime: { aid: 1, slug: 's', title: 's' }, numeros: [1], numero: 1, idioma: 'SUB' } as const;
    nav.superior = { ...viendo, numeros: [1] };
    responder('anilist_retorno', { error: null });
    await atenderAutorizacion();
    expect(nav.superior?.tipo).toBe('reproducir');
    expect(sync.cuenta?.nombre).toBe('ana');
  });

  for (const [caso, guardado, puesto] of [['sin ninguno guardado, el de Mado', null, '56474'], ['con uno guardado, ese', '12345', '12345']] as const) {
    it(`Client ID de la reserva: ${caso}`, async () => {
      responder('leer_ajuste', guardado);
      render(SeccionAnilist);
      await asentar();
      expect((screen.getByLabelText('Client ID') as HTMLInputElement).value).toBe(puesto);
    });
  }
});
