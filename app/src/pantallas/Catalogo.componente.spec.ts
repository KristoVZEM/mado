import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import Catalogo from './Catalogo.svelte';
import type { ResultadoBusqueda } from '../../../core/src/index.ts';
import { fuentes } from '../lib/fuentes.ts';
import { nav } from '../lib/navegacion.svelte.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';

const S = (aid: number, title: string): ResultadoBusqueda => ({ aid, slug: `s-${aid}`, title });
const NUNCA = new Promise<ResultadoBusqueda[]>(() => {});
const guardadas = (filas: object) =>
  responder('leer_ajuste', (a: unknown) => ((a as { clave: string }).clave === 'catalogo_filas' ? JSON.stringify(filas) : null));

describe('Catálogo: carga de las filas', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    vi.mocked(fuentes.catalogo).mockReset();
    consola = vigilarConsola();
  });
  afterEach(() => consola.parar());

  it('enseña cada fila en cuanto llega, sin esperar a la otra', async () => {
    vi.mocked(fuentes.catalogo).mockImplementation((o) => (o?.orden === 'popular' ? Promise.resolve([S(1, 'Popular')]) : NUNCA));
    render(Catalogo);
    await asentar();
    expect(screen.getByText('Popular')).toBeTruthy();
    expect(consola.mensajes()).toEqual([]);
  });

  it('enseña las filas guardadas mientras llegan las nuevas', async () => {
    guardadas({ populares: [S(1, 'De ayer')] });
    vi.mocked(fuentes.catalogo).mockReturnValue(NUNCA);
    render(Catalogo);
    await asentar();
    expect(screen.getByText('De ayer')).toBeTruthy();
  });

  it('las nuevas sustituyen a las guardadas y se guardan', async () => {
    guardadas({ populares: [S(1, 'De ayer')] });
    vi.mocked(fuentes.catalogo).mockResolvedValue([S(2, 'De hoy')]);
    render(Catalogo);
    await asentar();
    expect(screen.queryByText('De ayer')).toBeNull();
    expect(screen.getAllByText('De hoy')).toHaveLength(2);
    const ultima = llamadasA('guardar_ajuste').at(-1) as { clave: string; valor: string };
    expect(ultima.clave).toBe('catalogo_filas');
    expect(JSON.parse(ultima.valor)).toEqual({ populares: [S(2, 'De hoy')], recientes: [S(2, 'De hoy')] });
  });

  it('si la fuente falla se quedan las guardadas, con el aviso', async () => {
    guardadas({ populares: [S(1, 'De ayer')] });
    vi.mocked(fuentes.catalogo).mockRejectedValue(new Error('caída'));
    render(Catalogo);
    await asentar();
    expect(screen.getByText('De ayer')).toBeTruthy();
    expect(screen.getByRole('alert')).toBeTruthy();
  });

  it('las filas nuevas no encogen una lista que ya se amplió', async () => {
    guardadas({ populares: [S(1, 'De ayer')] });
    let llegar!: (r: ResultadoBusqueda[]) => void;
    vi.mocked(fuentes.catalogo).mockImplementation((o) => (o?.orden === 'popular' ? new Promise((r) => (llegar = r)) : NUNCA));
    render(Catalogo);
    await asentar();
    nav.catalogo.listados.populares = { resultados: [S(1, 'De ayer'), S(3, 'Página 2')], pagina: 2, fin: false, guardada: true };
    llegar([S(2, 'De hoy')]);
    await asentar();
    expect(nav.catalogo.listados.populares?.resultados.map((r) => r.aid)).toEqual([2, 1, 3]);
    expect(nav.catalogo.listados.populares?.pagina).toBe(2);
  });
});
