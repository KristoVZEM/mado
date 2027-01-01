import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { EntradaLista } from '../../../core/src/index.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, vigilarConsola } from '../pruebas/vigilar.ts';
import { cancelarVistaPrevia, cargarCuenta, confirmarVistaPrevia, desconectar, sincronizarAhora, sync } from './sync.svelte.ts';

// De la sincronización al importador, con la base y la red falsas: cuándo arranca, qué cuenta y cuándo se para.

const entrada = (anilistId: number): EntradaLista => ({
  anilistId, estado: 1, actualizado: 1, progreso: 0, malId: null, adulto: false, titulo: `Obra ${anilistId}`,
});
const red = vi.hoisted(() => ({ obra: async (_id: number): Promise<null> => null, subidas: 0 }));
vi.mock('../../../core/src/index.ts', async (original) => ({
  ...(await original<object>()),
  listaUsuario: vi.fn(async () => [entrada(1), entrada(2), { ...entrada(3), adulto: true }]),
  // AniList ya no tiene la obra: se descarta sin buscarla en la fuente.
  obraPorId: vi.fn((_c: unknown, id: number) => red.obra(id)),
  guardarEntradas: vi.fn(async () => (red.subidas++, { ok: 0, fallos: [] })),
}));

describe('traer la lista tras sincronizar', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(async () => {
    reiniciarTauri();
    backendVacio();
    red.obra = async () => null;
    red.subidas = 0;
    Object.assign(sync, { cuenta: null, fase: 'reposo', mensaje: '', plan: null, importacion: null, noAnadidas: [], porBuscar: null });
    responder('leer_cuenta', { usuarioId: 42, nombre: 'ana', ultimaSync: 1000 });
    responder('importacion_pendientes', (a: unknown) => (a as { ids: number[] }).ids);
    responder('importacion_no_anadidas', [{ anilistId: 1, titulo: 'Obra 1' }, { anilistId: 2, titulo: 'Obra 2' }]);
    await cargarCuenta();
    consola = vigilarConsola();
  });
  afterEach(() => {
    expect(consola.mensajes()).toEqual([]);
    consola.parar();
  });

  it('una sincronización completa trae lo que falta y deja el resultado, sin subir nada', async () => {
    await sincronizarAhora();
    await asentar();
    expect(sync.importacion).toEqual({ total: 2, hechas: 2, anadidas: 0, noAnadidas: 2, fin: 'completa' });
    expect(sync.noAnadidas.map((n) => n.titulo)).toEqual(['Obra 1', 'Obra 2']);
    expect(red.subidas).toBe(0);
  });

  it('la primera vez cuenta las que se buscarán y no trae nada hasta confirmar', async () => {
    responder('leer_cuenta', { usuarioId: 42, nombre: 'ana', ultimaSync: null });
    await sincronizarAhora();
    await asentar();
    expect(sync.fase).toBe('vista-previa');
    expect(sync.porBuscar).toBe(2);
    expect(llamadasA('importacion_descartar')).toHaveLength(0);
    await confirmarVistaPrevia();
    await asentar();
    expect(sync.porBuscar).toBeNull();
    expect(llamadasA('importacion_descartar')).toHaveLength(2);
  });

  it('si se cancela la vista previa no trae nada', async () => {
    responder('leer_cuenta', { usuarioId: 42, nombre: 'ana', ultimaSync: null });
    await sincronizarAhora();
    cancelarVistaPrevia();
    await asentar();
    expect(sync.porBuscar).toBeNull();
    expect(llamadasA('importacion_descartar')).toHaveLength(0);
  });

  it('enseña por dónde va y, al desconectar, se para y no deja nada en pantalla', async () => {
    let soltar = () => {};
    red.obra = (id) => (id === 1 ? Promise.resolve(null) : new Promise((r) => (soltar = () => r(null))));
    await sincronizarAhora();
    await asentar();
    expect(sync.importacion).toEqual({ total: 2, hechas: 1, anadidas: 0, noAnadidas: 1, fin: null });
    await desconectar();
    soltar();
    await asentar();
    expect(sync.importacion).toBeNull();
    expect(sync.noAnadidas).toEqual([]);
  });

  it('una pasada sin nada que buscar no borra el resultado de la anterior', async () => {
    await sincronizarAhora();
    await asentar();
    responder('importacion_pendientes', []);
    await sincronizarAhora();
    await asentar();
    expect(sync.importacion?.total).toBe(2);
  });
});
