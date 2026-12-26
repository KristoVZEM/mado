import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import type { EntradaBiblioteca } from '../lib/datos.ts';
import { fuentes } from '../lib/fuentes.ts';
import { sincronizarAhora, sincronizarAlVolver } from '../lib/sync.svelte.ts';
import { backendConDatos } from '../pruebas/datos.ts';
import { llamadasA, reiniciarTauri, responder } from '../pruebas/tauriFalso.ts';
import { asentar, reiniciarNavegacion, vigilarConsola } from '../pruebas/vigilar.ts';
import Biblioteca from './Biblioteca.svelte';
import Ficha from './Ficha.svelte';
import Inicio from './Inicio.svelte';

// Lo que se ve en otro equipo llega con la sincronización: la pantalla abierta tiene que enseñarlo sin salir y volver a entrar.

const lista = vi.hoisted(() => ({ progreso: 5, estado: 1 }));
vi.mock('../../../core/src/index.ts', async (original) => ({
  ...(await original<object>()),
  listaUsuario: vi.fn(async () => [{ anilistId: 100, estado: lista.estado, actualizado: 2000, progreso: lista.progreso }]),
}));
vi.mock('../lib/popularesInicio.ts', () => ({ popularesDeInicio: vi.fn(async () => []) }));

const SERIE = { aid: 1, slug: 'serie-de-prueba', title: 'Serie de prueba' };
const ENTRADA: EntradaBiblioteca = {
  aid: 1, slug: SERIE.slug, titulo: SERIE.title, estado: 1, ultimoEpisodio: 3, vistoEn: null, vistos: 3, total: 12, puntuacion: null, generos: [],
};

describe('la pantalla abierta se pone al día cuando la sincronización baja cambios', () => {
  let consola: ReturnType<typeof vigilarConsola>;
  beforeEach(() => {
    reiniciarTauri();
    reiniciarNavegacion();
    backendConDatos();
    lista.progreso = 5;
    responder('leer_cuenta', { usuarioId: 42, nombre: 'k', ultimaSync: 1000 });
    responder('series_para_sync', [{ aid: 1, anilistId: 100, estado: 1, actualizado: 0, progreso: 3, episodios: 12 }]);
    // La base, tras la bajada: vistos hasta el 5.
    responder('aplicar_bajadas', () => {
      responder('listar_biblioteca', { siguiendo: [{ ...ENTRADA, ultimoEpisodio: 5, vistos: 5 }], favoritos: [] });
      responder('continuar_viendo', []);
      responder('episodios_vistos', [1, 2, 3, 4, 5]);
      return 1;
    });
    vi.mocked(fuentes.episodios).mockResolvedValue({
      title: SERIE.title, episodes: [1, 2, 3, 4, 5, 6].map((n) => ({ id: n, number: n })), synopsis: '', genres: [], status: '', anio: 2026, malId: null,
    });
    consola = vigilarConsola();
  });
  afterEach(() => {
    expect(consola.mensajes()).toEqual([]);
    consola.parar();
  });

  it('Ficha: el botón grande pasa al siguiente episodio sin ver', async () => {
    const { container } = render(Ficha, { anime: SERIE });
    const grande = () => container.querySelector('.acciones .principal')?.textContent;
    await asentar();
    expect(grande()).toMatch(/4/);
    await sincronizarAhora();
    await asentar();
    expect(grande()).toMatch(/6/);
  });

  it('Biblioteca: vuelve a leer la lista', async () => {
    const { container } = render(Biblioteca);
    await asentar();
    const antes = container.querySelector('.cuadricula')!.textContent;
    await sincronizarAhora();
    await asentar();
    expect(container.querySelector('.cuadricula')!.textContent).not.toBe(antes);
  });

  it('Inicio: lo terminado en otro equipo sale de «Continuar viendo»', async () => {
    render(Inicio);
    await asentar();
    expect(llamadasA('continuar_viendo')).toHaveLength(1);
    await sincronizarAhora();
    await asentar();
    expect(llamadasA('continuar_viendo')).toHaveLength(2);
    expect(screen.queryByText(/Continuar viendo/)).toBeNull();
  });

  it('Inicio: si la bajada llega mientras aún está cargando, vuelve a leer al terminar', async () => {
    let soltar!: () => void;
    const espera = new Promise<void>((r) => (soltar = r));
    responder('continuar_viendo', () => espera.then(() => []));
    render(Inicio);
    await asentar();
    await sincronizarAhora();
    await asentar();
    soltar();
    await asentar();
    expect(llamadasA('continuar_viendo')).toHaveLength(2);
  });

  it('volver a la app a los 5 minutos baja la lista y pone al día la pantalla; antes o escondida, no', async () => {
    const dejar = sincronizarAlVolver();
    try {
      lista.progreso = 3;
      render(Inicio);
      await asentar();
      await sincronizarAhora();
      vi.useFakeTimers({ toFake: ['Date'], now: Date.now() + 4 * 60_000 });
      lista.progreso = 5; // se vio en otro equipo
      window.dispatchEvent(new Event('focus'));
      await asentar();
      expect(llamadasA('aplicar_bajadas')).toHaveLength(0);
      vi.setSystemTime(Date.now() + 60_000);
      const estado = vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden');
      document.dispatchEvent(new Event('visibilitychange'));
      await asentar();
      expect(llamadasA('aplicar_bajadas')).toHaveLength(0);
      estado.mockRestore();
      document.dispatchEvent(new Event('visibilitychange'));
      window.dispatchEvent(new Event('focus'));
      await asentar();
      expect(llamadasA('aplicar_bajadas')).toHaveLength(1);
      expect(screen.queryByText(/Continuar viendo/)).toBeNull();
    } finally {
      vi.useRealTimers();
      dejar();
    }
  });

  it('si la sincronización no trae nada, las pantallas no se recargan', async () => {
    lista.progreso = 3;
    render(Inicio);
    await asentar();
    await sincronizarAhora();
    await asentar();
    expect(llamadasA('aplicar_bajadas')).toHaveLength(0);
    expect(llamadasA('continuar_viendo')).toHaveLength(1);
  });
});
