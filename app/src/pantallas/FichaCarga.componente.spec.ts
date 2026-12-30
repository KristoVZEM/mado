import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import { fetch } from '@tauri-apps/plugin-http';
import Ficha from './Ficha.svelte';
import { fuentes } from '../lib/fuentes.ts';
import { backendVacio, SERIE_FALSA } from '../pruebas/datos.ts';
import { reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';

vi.mock('../lib/recomendacionesApp.ts', () => ({ recomendacionesDe: vi.fn(async () => []) }));

const DOS_DIAS = 2 * 86_400_000;

describe('Ficha: datos de AniList caducados', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendVacio();
    responder('vinculo_con_media', {
      vinculo: { aid: SERIE_FALSA.aid, anilistId: 100, confianza: 1, origen: 'auto', actualizado: Date.now() - DOS_DIAS },
      media: {
        anilistId: 100, malId: null, tituloRomaji: 'Serie de prueba', tituloIngles: null, tituloNativo: null, sinopsis: null, generos: [],
        formato: 'TV', estudio: 'Estudio guardado', puntuacion: 80, episodios: 12, estado: 'FINISHED', portada: null, banner: null,
        siguienteEp: null, siguienteEn: null, sinonimos: [], anio: 2022, duracion: 24, actualizado: Date.now() - DOS_DIAS, relaciones: [],
      },
    });
    vi.mocked(fuentes.episodios).mockResolvedValue({
      title: 'Serie de prueba', episodes: [{ id: 1, number: 1 }], synopsis: '', genres: [], status: '', anio: 2022, malId: null,
    });
    consola = vigilarConsola();
  });
  afterEach(() => {
    vi.mocked(fetch).mockClear();
    consola.parar();
  });

  it('enseña los guardados sin esperar a que AniList conteste', async () => {
    vi.mocked(fetch).mockReturnValueOnce(new Promise<Response>(() => {}));
    render(Ficha, { anime: SERIE_FALSA });
    await asentar();
    expect(fetch).toHaveBeenCalled(); // los nuevos ya se han pedido
    expect(screen.getByText('Estudio guardado')).toBeTruthy();
    expect(consola.mensajes()).toEqual([]);
  });
});
