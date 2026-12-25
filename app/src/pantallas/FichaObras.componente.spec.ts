import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import Ficha from './Ficha.svelte';
import type { MediaAnilist } from '../lib/datos.ts';
import { fuentes } from '../lib/fuentes.ts';
import { irASeccion, nav } from '../lib/navegacion.svelte.ts';
import { recomendacionesDe } from '../lib/recomendacionesApp.ts';
import { obraDeAnilist } from '../lib/obraAnilistApp.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';

vi.mock('../lib/recomendacionesApp.ts', () => ({ recomendacionesDe: vi.fn(async () => []) }));
vi.mock('../lib/obraAnilistApp.ts', () => ({ obraDeAnilist: vi.fn(async () => null) }));

// Caso real (2026-11-30): animeav1 junta en una serie lo que AniList parte en «1st STAGE» y «2nd & 3rd STAGE».
const SBR = { aid: 3833, slug: 'steel-ball-run-jojo-no-kimyou-na-bouken', title: 'Steel Ball Run: JoJo no Kimyou na Bouken' };
const SIETE = { aid: 7, slug: 'violet-evergarden', title: 'Violet Evergarden' };

const media = (extra: Partial<MediaAnilist> = {}): MediaAnilist => ({
  anilistId: 210482, malId: 61469, tituloRomaji: 'JoJo no Kimyou na Bouken: Steel Ball Run - 2nd & 3rd STAGE', tituloIngles: null,
  tituloNativo: null, sinopsis: null, generos: [], formato: 'TV', estudio: null, puntuacion: null, episodios: 11, estado: 'RELEASING',
  portada: null, banner: null, siguienteEp: null, siguienteEn: null, sinonimos: [], anio: 2026, duracion: 24, actualizado: Date.now(),
  relaciones: [{ anilistId: 190327, tipo: 'PREQUEL', titulo: 'JoJo no Kimyou na Bouken: Steel Ball Run - 1st STAGE', portada: null }],
  ...extra,
});

function conVinculo(m: MediaAnilist) {
  responder('vinculo_con_media', { vinculo: { aid: SBR.aid, anilistId: m.anilistId, confianza: 1, origen: 'manual', actualizado: Date.now() }, media: m });
}

describe('Ficha: relacionadas y recomendaciones', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    vi.mocked(fuentes.episodios).mockResolvedValue({ title: SBR.title, episodes: [{ id: 1, number: 1 }], synopsis: '', genres: [], status: '', anio: 2026, malId: null });
    vi.mocked(fuentes.buscar).mockReset();
    vi.mocked(recomendacionesDe).mockReset();
    vi.mocked(recomendacionesDe).mockResolvedValue([]);
    vi.mocked(obraDeAnilist).mockReset();
    vi.mocked(obraDeAnilist).mockResolvedValue(null);
    consola = vigilarConsola();
  });
  afterEach(() => consola.parar());

  it('una relacionada con el mismo malId que la serie abierta no la reabre: lo avisa, sin buscar', async () => {
    conVinculo(media());
    vi.mocked(fuentes.episodios).mockResolvedValue({ title: SBR.title, episodes: [{ id: 1, number: 1 }], synopsis: '', genres: [], status: '', anio: 2026, malId: 61469 });
    vi.mocked(obraDeAnilist).mockResolvedValue(media({ anilistId: 190327, tituloRomaji: 'JoJo no Kimyou na Bouken: Steel Ball Run - 1st STAGE', relaciones: [] }));
    render(Ficha, { anime: SBR });
    await asentar();
    const superior = nav.superior;
    await fireEvent.click(screen.getByRole('button', { name: /1st STAGE/ }));
    await asentar();
    expect(nav.superior).toBe(superior);
    expect(screen.getByText(/es esta misma serie en animeav1/).closest('[role="status"]')).not.toBeNull();
    expect(fuentes.buscar).not.toHaveBeenCalled();
  });

  it('Stone Ocean Part 2 abre la serie que junta las dos partes (malId de la PREQUEL)', async () => {
    const STONE_OCEAN = { aid: 2901, slug: 'jojo-no-kimyou-na-bouken-part-6-stone-ocean', title: 'JoJo no Kimyou na Bouken Part 6: Stone Ocean' };
    const parte2 = 'JoJo no Kimyou na Bouken: Stone Ocean Part 2';
    conVinculo(media({ relaciones: [{ anilistId: 146722, tipo: 'OTHER', titulo: parte2, portada: null }] }));
    vi.mocked(obraDeAnilist).mockResolvedValue(media({
      anilistId: 146722, malId: 51367, tituloRomaji: parte2,
      relaciones: [{ anilistId: 131942, tipo: 'PREQUEL', titulo: 'Stone Ocean', portada: null, malId: 48661, episodios: 12 }],
    }));
    vi.mocked(fuentes.buscar).mockResolvedValue([STONE_OCEAN]);
    vi.mocked(fuentes.episodios).mockImplementation(async (slug: string) => slug === STONE_OCEAN.slug
      ? { title: STONE_OCEAN.title, episodes: Array.from({ length: 38 }, (_, i) => ({ id: i + 1, number: i + 1 })), synopsis: '', genres: [], status: '', anio: 2021, malId: 48661 }
      : { title: SBR.title, episodes: [{ id: 1, number: 1 }], synopsis: '', genres: [], status: '', anio: 2026, malId: 61469 });
    render(Ficha, { anime: SBR });
    await asentar();
    await fireEvent.click(screen.getByRole('button', { name: /Stone Ocean Part 2/ }));
    await asentar();
    expect(nav.superior).toEqual({ tipo: 'ficha', anime: STONE_OCEAN });
    expect(llamadasA('fuente_obra_guardar')).toContainEqual(expect.objectContaining({ anilistId: 146722 }));
  });

  it('enseña «Si te gustó esta…» con las recomendaciones, sin la propia obra ni las relacionadas', async () => {
    conVinculo(media());
    vi.mocked(recomendacionesDe).mockResolvedValue([
      { anilistId: 7, titulo: 'Violet Evergarden', portada: null, valoracion: 30 },
      { anilistId: 190327, titulo: 'JoJo no Kimyou na Bouken: Steel Ball Run - 1st STAGE', portada: null, valoracion: 20 },
      { anilistId: 210482, titulo: 'Ella misma', portada: null, valoracion: 10 },
    ]);
    render(Ficha, { anime: SBR });
    await asentar();
    expect(recomendacionesDe).toHaveBeenCalledWith(210482);
    const seccion = screen.getByRole('region', { name: 'Si te gustó esta…' });
    expect([...seccion.querySelectorAll('strong')].map((s) => s.textContent)).toEqual(['Violet Evergarden']);
  });

  it('pulsar una recomendación con coincidencia firme abre su Ficha', async () => {
    conVinculo(media());
    vi.mocked(recomendacionesDe).mockResolvedValue([{ anilistId: 7, titulo: 'Violet Evergarden', portada: null, valoracion: 30 }]);
    vi.mocked(fuentes.buscar).mockResolvedValue([SIETE]);
    render(Ficha, { anime: SBR });
    await asentar();
    await fireEvent.click(screen.getByRole('button', { name: /Violet Evergarden/ }));
    await asentar();
    expect(nav.superior).toEqual({ tipo: 'ficha', anime: SIETE });
  });

  it('mientras se resuelve una obra avisa «Buscando…» y no atiende otros clics', async () => {
    conVinculo(media());
    vi.mocked(recomendacionesDe).mockResolvedValue([{ anilistId: 7, titulo: 'Violet Evergarden', portada: null, valoracion: 30 }]);
    let soltar!: (r: typeof SIETE[]) => void;
    vi.mocked(fuentes.buscar).mockImplementation(() => new Promise((res) => { soltar = res; }));
    render(Ficha, { anime: SBR });
    await asentar();
    const boton = screen.getByRole('button', { name: /Violet Evergarden/ });
    await fireEvent.click(boton);
    await asentar();
    expect(screen.getByText('Buscando «Violet Evergarden» en animeav1…')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: /1st STAGE/ }));
    await asentar();
    expect(obraDeAnilist).toHaveBeenCalledTimes(1);
    soltar([SIETE]);
    await asentar();
    expect(nav.superior).toEqual({ tipo: 'ficha', anime: SIETE });
  });

  it('si el usuario se movió mientras se resolvía, no navega ni deja el aviso', async () => {
    conVinculo(media());
    vi.mocked(recomendacionesDe).mockResolvedValue([{ anilistId: 7, titulo: 'Violet Evergarden', portada: null, valoracion: 30 }]);
    let soltar!: (r: typeof SIETE[]) => void;
    vi.mocked(fuentes.buscar).mockImplementation(() => new Promise((res) => { soltar = res; }));
    render(Ficha, { anime: SBR });
    await asentar();
    await fireEvent.click(screen.getByRole('button', { name: /Violet Evergarden/ }));
    await asentar();
    irASeccion('biblioteca');
    const destino = nav.superior;
    soltar([SIETE]);
    await asentar();
    expect(nav.superior).toBe(destino);
    expect(screen.queryByText(/Buscando «/)).toBeNull();
  });

  it.each([
    { numeros: [10, 11], seVe: false },
    { numeros: [9, 10], seVe: true },
  ])('el chip «Próximo» (Ep. 11) con los episodios $numeros de animeav1: se ve = $seVe', async ({ numeros, seVe }) => {
    conVinculo(media({ siguienteEp: 11, siguienteEn: Math.floor(Date.now() / 1000) + 3600 }));
    vi.mocked(fuentes.episodios).mockResolvedValue({ title: SBR.title, episodes: numeros.map((n) => ({ id: n, number: n })), synopsis: '', genres: [], status: '', anio: 2026, malId: 61469 });
    const { container } = render(Ficha, { anime: SBR });
    await asentar();
    expect(container.textContent).toContain('2 episodios');
    expect(container.textContent?.includes('Próximo: Ep. 11')).toBe(seVe);
  });

  it('sin recomendaciones (o si AniList falla) no hay sección ni errores a la vista', async () => {
    conVinculo(media());
    vi.mocked(recomendacionesDe).mockRejectedValue(new Error('sin red'));
    const { container } = render(Ficha, { anime: SBR });
    await asentar();
    expect(container.textContent).not.toContain('Si te gustó esta');
    expect(screen.queryByRole('alert')).toBeNull();
  });
});
