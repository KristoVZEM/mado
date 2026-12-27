import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render } from '@testing-library/svelte';
import Ficha from './Ficha.svelte';
import type { MediaAnilist } from '../lib/datos.ts';
import { fuentes } from '../lib/fuentes.ts';
import { obraDeAnilist } from '../lib/obraAnilistApp.ts';
import { backendVacio } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';

vi.mock('../lib/recomendacionesApp.ts', () => ({ recomendacionesDe: vi.fn(async () => []) }));
vi.mock('../lib/obraAnilistApp.ts', () => ({ obraDeAnilist: vi.fn(async () => null) }));

// animeav1 junta en 25 episodios lo que AniList cuenta como 12 + 13.
const SPY = { aid: 3548, slug: 'spy-x-family', title: 'Spy x Family' };
const media = (extra: Partial<MediaAnilist>): MediaAnilist => ({
  anilistId: 140960, malId: 50265, tituloRomaji: 'SPY×FAMILY', tituloIngles: null, tituloNativo: null, sinopsis: null, generos: [],
  formato: 'TV', estudio: null, puntuacion: null, episodios: 12, estado: 'FINISHED', portada: null, banner: null, siguienteEp: null,
  siguienteEn: null, sinonimos: [], anio: 2022, duracion: 24, actualizado: Date.now(),
  relaciones: [{ anilistId: 142838, tipo: 'SEQUEL', titulo: 'SPY×FAMILY Part 2', portada: null }], ...extra,
});
const conEpisodios = (n: number) => ({
  title: SPY.title, episodes: Array.from({ length: n }, (_, i) => ({ id: i + 1, number: i + 1 })), synopsis: '', genres: [], status: '',
  anio: 2022, malId: 50265,
});

describe('Ficha: series que animeav1 junta', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  const conVinculo = (confianza: number) =>
    responder('vinculo_con_media', {
      vinculo: { aid: SPY.aid, anilistId: 140960, confianza, origen: 'auto', actualizado: Date.now() }, media: media({}),
    });
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    conVinculo(1);
    vi.mocked(obraDeAnilist).mockReset();
    vi.mocked(obraDeAnilist).mockResolvedValue(media({ anilistId: 142838, malId: 50602, episodios: 13, relaciones: [] }));
    vi.mocked(fuentes.episodios).mockReset();
    consola = vigilarConsola();
  });
  afterEach(() => consola.parar());

  it('con la lista de la fuente, guarda qué episodios son de cada obra', async () => {
    vi.mocked(fuentes.episodios).mockResolvedValue(conEpisodios(25));
    render(Ficha, { anime: SPY });
    await asentar();
    expect(llamadasA('guardar_partes')).toEqual([{
      aid: SPY.aid,
      primera: 140960,
      partes: [{ anilistId: 140960, desde: 1, hasta: 12 }, { anilistId: 142838, desde: 13, hasta: 25 }],
    }]);
  });

  it('si no sobran episodios no pregunta a AniList', async () => {
    vi.mocked(fuentes.episodios).mockResolvedValue(conEpisodios(12));
    render(Ficha, { anime: SPY });
    await asentar();
    expect(obraDeAnilist).not.toHaveBeenCalled();
    expect(llamadasA('guardar_partes')).toEqual([{ aid: SPY.aid, primera: 140960, partes: [] }]);
  });
});
