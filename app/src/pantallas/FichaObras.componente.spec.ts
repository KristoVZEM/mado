import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, render, screen } from '@testing-library/svelte';
import Ficha from './Ficha.svelte';
import type { MediaAnilist } from '../lib/datos.ts';
import { fuentes } from '../lib/fuentes.ts';
import { nav } from '../lib/navegacion.svelte.ts';
import { recomendacionesDe } from '../lib/recomendacionesApp.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';

vi.mock('../lib/recomendacionesApp.ts', () => ({ recomendacionesDe: vi.fn(async () => []) }));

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
    consola = vigilarConsola();
  });
  afterEach(() => consola.parar());

  it('una relacionada que en animeav1 es esta misma serie no reabre la Ficha: lo avisa', async () => {
    conVinculo(media());
    vi.mocked(fuentes.buscar).mockResolvedValue([SBR]);
    render(Ficha, { anime: SBR });
    await asentar();
    const superior = nav.superior;
    await fireEvent.click(screen.getByRole('button', { name: /1st STAGE/ }));
    await asentar();
    expect(nav.superior).toBe(superior);
    expect(screen.getByText(/es esta misma serie en animeav1/).closest('[role="status"]')).not.toBeNull();
    expect(fuentes.buscar).toHaveBeenCalledWith('JoJo no Kimyou na Bouken: Steel Ball Run - 1st STAGE');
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

  it('sin recomendaciones (o si AniList falla) no hay sección ni errores a la vista', async () => {
    conVinculo(media());
    vi.mocked(recomendacionesDe).mockRejectedValue(new Error('sin red'));
    const { container } = render(Ficha, { anime: SBR });
    await asentar();
    expect(container.textContent).not.toContain('Si te gustó esta');
    expect(screen.queryByRole('alert')).toBeNull();
  });
});
