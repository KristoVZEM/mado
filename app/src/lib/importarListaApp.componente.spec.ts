import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { EntradaLista } from '../../../core/src/index.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { crearImportador } from './importarListaApp.ts';

// Está entre las pruebas de componentes porque el módulo importa Tauri y no carga en Node.
const entrada = (anilistId: number): EntradaLista => ({
  anilistId, estado: 1, actualizado: 1, progreso: 0, malId: null, adulto: false, titulo: 'Obra',
});

describe('crearImportador', () => {
  const cliente = { consultar: vi.fn(async () => ({ Media: null })) };
  const crear = () => crearImportador({ refrescar: () => {}, alAvanzar: () => {}, cliente: cliente as never });

  beforeEach(() => {
    reiniciarTauri();
    backendVacio();
    cliente.consultar.mockClear();
    responder('importacion_pendientes', [1, 2]);
  });

  it('solo hay una pasada a la vez', async () => {
    const i = crear();
    const [a, b] = await Promise.all([i.importar([entrada(1), entrada(2)]), i.importar([entrada(1), entrada(2)])]);
    expect(a).toEqual(b);
    expect(llamadasA('importacion_pendientes')).toHaveLength(1);
    expect(llamadasA('importacion_descartar')).toHaveLength(2);
  });

  it('parar corta la pasada en curso y la siguiente funciona', async () => {
    const i = crear();
    const p = i.importar([entrada(1), entrada(2)]);
    i.parar();
    expect((await p)?.fin).toBe('cancelada');
    expect((await i.importar([entrada(1), entrada(2)]))?.fin).toBe('completa');
  });

  it('nunca sube nada a AniList', async () => {
    await crear().importar([entrada(1)]);
    for (const [consulta] of cliente.consultar.mock.calls as unknown as [string][]) expect(consulta).not.toMatch(/mutation/);
  });
});
