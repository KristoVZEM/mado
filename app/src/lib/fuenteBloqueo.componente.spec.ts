import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fetch } from '@tauri-apps/plugin-http';
import { SinConexion, SinRed } from '../../../core/src/errors.ts';
import { avisarFalloDeFuente, fuente, fuenteRecuperada, reintentarFuente } from './fuente.svelte.ts';
import { fuentes } from './fuentes.ts';
import { URL_SONDA } from './sondaRed.ts';

// La sonda pregunta a AniList por el `fetch` de plugin-http, falseado en `pruebas/preparar.ts` (contesta 200).
const fetchFalso = vi.mocked(fetch);
const llamadasSonda = () => fetchFalso.mock.calls.filter(([url]) => String(url) === URL_SONDA).length;
const sinInternet = () => fetchFalso.mockImplementation(async () => {
  throw new TypeError('error sending request');
});

let aviso: ReturnType<typeof vi.spyOn>;

beforeEach(() => {
  fuenteRecuperada();
  Object.assign(fuente, { descartado: false, probando: false });
  fetchFalso.mockClear();
  aviso = vi.spyOn(console, 'warn').mockImplementation(() => {});
});

afterEach(() => {
  fetchFalso.mockReset();
  fetchFalso.mockImplementation(async () => new Response(JSON.stringify({ data: {} }), { status: 200 }));
  aviso.mockRestore();
});

describe('bloqueo del proveedor', () => {
  it('si la fuente no contesta pero AniList sí, el aviso pasa de «no responde» a bloqueo y lo anota', async () => {
    avisarFalloDeFuente(new SinConexion('sin respuesta de https://x.test/'), 'death-note');
    expect(fuente.causa).toBe('red');
    await vi.waitFor(() => expect(fuente.causa).toBe('bloqueo'));
    expect(llamadasSonda()).toBe(1);
    expect(aviso).toHaveBeenCalledWith(expect.stringMatching(/bloqueo del proveedor/));
  });

  it('si tampoco contesta AniList, se queda en «no responde»', async () => {
    sinInternet();
    avisarFalloDeFuente(new SinConexion('x'), 'death-note');
    await vi.waitFor(() => expect(llamadasSonda()).toBe(1));
    await new Promise((r) => setTimeout(r, 0));
    expect(fuente.causa).toBe('red');
    expect(aviso).not.toHaveBeenCalled();
  });

  it('un 5xx no hace sospechar de bloqueo: el servidor contestó', async () => {
    avisarFalloDeFuente(new SinRed('HTTP 502 en https://x.test/'), 'death-note');
    await new Promise((r) => setTimeout(r, 0));
    expect(fuente.causa).toBe('red');
    expect(llamadasSonda()).toBe(0);
  });

  it('si la fuente vuelve mientras se pregunta a AniList, no aparece el aviso de bloqueo', async () => {
    let contestar!: () => void;
    fetchFalso.mockImplementation(
      () => new Promise<Response>((r) => (contestar = () => r(new Response('{}', { status: 200 })))),
    );
    avisarFalloDeFuente(new SinConexion('x'), 'death-note');
    await vi.waitFor(() => expect(llamadasSonda()).toBe(1));
    fuenteRecuperada();
    contestar();
    await new Promise((r) => setTimeout(r, 0));
    expect(fuente.causa).toBeNull();
  });

  it('con el bloqueo detectado, otro fallo de conexión lo mantiene sin volver a preguntar', async () => {
    avisarFalloDeFuente(new SinConexion('x'), 'a');
    await vi.waitFor(() => expect(fuente.causa).toBe('bloqueo'));
    avisarFalloDeFuente(new SinConexion('x'), 'b');
    await new Promise((r) => setTimeout(r, 0));
    expect(fuente.causa).toBe('bloqueo');
    expect(llamadasSonda()).toBe(1);
  });

  it('Reintentar vuelve a mirar: bloqueo si AniList contesta, «no responde» si no', async () => {
    vi.mocked(fuentes.buscar).mockRejectedValueOnce(new SinConexion('x'));
    await reintentarFuente();
    expect(fuente.causa).toBe('bloqueo');
    expect(fuente.probando).toBe(false);

    sinInternet();
    vi.mocked(fuentes.buscar).mockRejectedValueOnce(new SinConexion('x'));
    await reintentarFuente();
    expect(fuente.causa).toBe('red');
  });

  it('Reintentar con la fuente de vuelta quita el aviso de bloqueo', async () => {
    fuente.causa = 'bloqueo';
    await reintentarFuente();
    expect(fuente.causa).toBeNull();
  });
});
