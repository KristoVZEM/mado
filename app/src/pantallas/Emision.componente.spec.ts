import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import { fetch } from '@tauri-apps/plugin-http';
import Emision from './Emision.svelte';
import { SinRed } from '../../../core/src/errors.ts';
import type { ResultadoBusqueda } from '../../../core/src/index.ts';
import type { EntradaEmision } from '../lib/datos.ts';
import { fuentes, fuentesFondo } from '../lib/fuentes.ts';
import { nav } from '../lib/navegacion.svelte.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';

// Un miércoles a mediodía (hora local): lo que sale 10 minutos después cae siempre en el día seleccionado.
// Se falsea solo `Date`: las esperas de `asentar` siguen siendo reales.
const AHORA = new Date(2026, 11, 23, 12, 0, 0);
const ahoraS = AHORA.getTime() / 1000;

const e = (anilistId: number, titulo: string, extra: Partial<EntradaEmision> = {}): EntradaEmision => ({
  anilistId, episodio: 3, emiteEn: ahoraS + 600, tituloRomaji: titulo, tituloIngles: null, portada: null, banner: null, formato: 'TV',
  sinonimos: [], aid: null, slug: null, tituloSerie: null, estado: null, malId: null, relaciones: [], vinculada: false, comprobadoEn: null, ...extra,
});

const FRIEREN = { aid: 20, slug: 'sousou-no-frieren', title: 'Sousou no Frieren' };
const AVISO = 'No se pudo comprobar toda la agenda en animeav1; puede faltar alguna serie.';
const titulos = () => [...document.querySelectorAll('.agenda strong')].map((s) => s.textContent);

/** Se monta y espera a que acaben la carga y la comprobación. */
async function montado() {
  const vista = render(Emision);
  await asentar();
  await asentar();
  return vista;
}

/** Una promesa que la prueba resuelve cuando quiere. */
function pendiente<T>() {
  let resolver!: (v: T) => void;
  const promesa = new Promise<T>((r) => (resolver = r));
  return { promesa, resolver };
}

describe('Emisión: solo lo que está en animeav1', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['Date'], now: AHORA });
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    // La agenda está recién cargada: no se vuelve a pedir a AniList.
    responder('leer_ajuste', (args: unknown) =>
      (args as { clave: string }).clave === 'anilist_agenda_cargada' ? String(AHORA.getTime()) : null,
    );
    vi.mocked(fuentesFondo.catalogo).mockReset();
    vi.mocked(fuentesFondo.catalogo).mockResolvedValue([FRIEREN]);
    vi.mocked(fuentesFondo.buscar).mockReset();
    vi.mocked(fuentesFondo.buscar).mockResolvedValue([]);
    vi.mocked(fuentes.buscar).mockClear();
    consola = vigilarConsola();
  });
  afterEach(() => {
    consola.parar();
    vi.useRealTimers();
  });

  it('enseña lo vinculado y lo encontrado; oculta lo que no está; no toca los vínculos', async () => {
    responder('emision_entre', [
      e(1, 'Mi serie', { aid: 7, slug: 'mi-serie', tituloSerie: 'Mi serie', vinculada: true, estado: 1 }),
      e(2, 'Sousou no Frieren'),
      e(3, 'Pocket Monsters (2023)'),
      e(4, 'Ya comprobada que no está', { comprobadoEn: AHORA.getTime() }),
    ]);
    await montado();
    expect(titulos()).toContain('Mi serie');
    expect(titulos()).toContain('Sousou no Frieren');
    expect(titulos()).not.toContain('Pocket Monsters (2023)');
    expect(titulos()).not.toContain('Ya comprobada que no está');
    expect(llamadasA('fuente_obra_guardar')).toEqual(expect.arrayContaining([
      expect.objectContaining({ anilistId: 2, serie: { aid: 20, slug: 'sousou-no-frieren', titulo: 'Sousou no Frieren' } }),
      expect.objectContaining({ anilistId: 3, serie: null }),
    ]));
    expect(llamadasA('fijar_vinculo')).toEqual([]);
    expect(screen.queryByRole('alert')).toBeNull();
    expect(screen.queryByText(AVISO)).toBeNull();
    expect(consola.mensajes()).toEqual([]);
  });

  it('si todo lo del día se comprobó y no está, lo dice', async () => {
    responder('emision_entre', [e(3, 'Pocket Monsters (2023)')]);
    await montado();
    expect(screen.getByRole('heading', { name: 'Nada de este día está en animeav1' })).toBeTruthy();
    expect(screen.queryByText('Sin emisiones guardadas este día')).toBeNull();
    expect(screen.queryByText(AVISO)).toBeNull();
  });

  it('sin emisiones guardadas ese día, lo dice', async () => {
    await montado();
    expect(screen.getByRole('heading', { name: 'Sin emisiones guardadas este día' })).toBeTruthy();
  });

  it('si no se pudo comprobar todo, avisa y no afirma que no esté', async () => {
    vi.mocked(fuentesFondo.buscar).mockRejectedValue(new SinRed('sin red'));
    responder('emision_entre', [e(3, 'Pocket Monsters (2023)')]);
    await montado();
    expect(screen.getByText(AVISO)).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Sin series comprobadas este día' })).toBeTruthy();
    expect(screen.queryByText('Nada de este día está en animeav1')).toBeNull();
    expect(consola.mensajes()).toEqual([expect.stringContaining('comprobar agenda SinRed')]);
  });

  it('mientras comprueba enseña el esqueleto; con «Solo lo que sigo», el vacío de lo que sigues', async () => {
    vi.mocked(fuentesFondo.catalogo).mockReturnValue(new Promise<ResultadoBusqueda[]>(() => {}));
    responder('emision_entre', [e(2, 'Sousou no Frieren')]);
    await montado();
    expect(screen.getByRole('status', { name: 'Cargando' })).toBeTruthy();
    expect(screen.getByText('Comprobando qué series están en animeav1…')).toBeTruthy();
    expect(document.querySelector('.vacio')).toBeNull();

    await fireEvent.click(screen.getByRole('checkbox', { name: 'Solo lo que sigo' }));
    expect(screen.getByRole('heading', { name: 'Nada de lo que sigues sale este día' })).toBeTruthy();
    expect(screen.queryByRole('status', { name: 'Cargando' })).toBeNull();
  });

  it('mientras se actualiza la agenda, un día sin nada visible enseña el esqueleto', async () => {
    responder('leer_ajuste', null);
    vi.mocked(fetch).mockReturnValueOnce(new Promise<Response>(() => {}));
    responder('emision_entre', [e(2, 'Sousou no Frieren')]);
    await montado();
    expect(screen.getByText('Actualizando la agenda…')).toBeTruthy();
    expect(screen.getByRole('status', { name: 'Cargando' })).toBeTruthy();
    expect(document.querySelector('.vacio')).toBeNull();
  });

  it('al salir de la pantalla a media comprobación no pide ni guarda nada más', async () => {
    const primera = pendiente<ResultadoBusqueda[]>();
    vi.mocked(fuentesFondo.buscar).mockReturnValueOnce(primera.promesa);
    responder('emision_entre', [e(3, 'Primera'), e(4, 'Segunda', { emiteEn: ahoraS + 700 })]);
    const { unmount } = await montado();
    expect(fuentesFondo.buscar).toHaveBeenCalledTimes(1);
    unmount();
    primera.resolver([]);
    await asentar();
    expect(fuentesFondo.buscar).toHaveBeenCalledTimes(1);
    // Lo que ya estaba en marcha sí se recuerda; lo siguiente ni se pide ni se guarda.
    expect(llamadasA('fuente_obra_guardar')).toEqual([{ anilistId: 3, serie: null }]);
  });

  it('pulsar una serie encontrada abre su ficha sin buscar ni fijar vínculos', async () => {
    responder('emision_entre', [e(2, 'Sousou no Frieren')]);
    await montado();
    await fireEvent.click(document.querySelector('.tarjeta')!);
    await asentar();
    expect(nav.superior).toEqual({ tipo: 'ficha', anime: FRIEREN });
    expect(llamadasA('fijar_vinculo')).toEqual([]);
    expect(fuentes.buscar).not.toHaveBeenCalled();
    expect(fuentesFondo.buscar).not.toHaveBeenCalled();
  });
});
