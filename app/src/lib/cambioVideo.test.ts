import { beforeEach, mock, test } from 'node:test';
import assert from 'node:assert/strict';
import { SinServidor } from '../../../core/src/errors.ts';
import type { Idioma, Playable } from '../../../core/src/index.ts';
import { crearCambioDeVideo, type EstadoVideo } from './cambioVideo.ts';

const de = (servidor: string): Playable => ({ url: `https://x/${servidor}`, headers: {}, userAgent: 'ua', servidor });

/** Cada llamada a `resolver` gasta una respuesta: un servidor, o el error con el que falla. */
function preparar(...respuestas: (string | Error)[]) {
  const v: EstadoVideo = { fase: 'listo', mensaje: '', playable: de('HLS'), cambiandoServidor: false, cambiandoIdioma: false };
  const pedidos: { idioma: Idioma; excluidos: readonly string[]; elegido?: string }[] = [];
  const cargas: { servidor?: string; inicio?: number }[] = [];
  const avisos: string[] = [];
  const recordados: (string | undefined)[] = [];
  const idiomas: Idioma[] = [];
  const pantalla = { viva: true, idioma: 'SUB' as Idioma };
  const c = crearCambioDeVideo(v, {
    idioma: () => pantalla.idioma,
    posicion: () => 120,
    resolver: async (idioma, excluidos = [], elegido) => {
      pedidos.push({ idioma, excluidos, elegido });
      const r = respuestas.shift();
      if (r === undefined) throw new Error('la prueba no esperaba otra resolución');
      if (r instanceof Error) throw r;
      return de(r);
    },
    cargar: async (p, inicio) => void cargas.push({ servidor: p.servidor, inicio }),
    empezarEn: () => {},
    recordarServidor: (p) => recordados.push(p.servidor),
    alCambiarIdioma: (n) => (idiomas.push(n), (pantalla.idioma = n)),
    avisar: (t) => avisos.push(t),
    viva: () => pantalla.viva,
  });
  return { v, c, pedidos, cargas, avisos, recordados, idiomas, pantalla };
}

beforeEach(() => {
  mock.restoreAll();
  mock.method(console, 'error', () => {});
});

test('si el servidor falla, carga otro en el mismo segundo', async () => {
  const p = preparar('MP4Upload');
  await p.c.probarOtroServidor();
  assert.deepEqual(p.pedidos[0]!.excluidos, ['HLS']);
  assert.deepEqual(p.cargas, [{ servidor: 'MP4Upload', inicio: 120 }]);
  assert.equal(p.v.playable?.servidor, 'MP4Upload');
  assert.equal(p.v.cambiandoServidor, false);
});

test('los que ya fallaron se acumulan; elegir uno a mano los olvida', async () => {
  const p = preparar('MP4Upload', 'HLS', 'MP4Upload');
  await p.c.probarOtroServidor();
  await p.c.elegirServidor('HLS', ['HLS', 'MP4Upload', 'Otro']);
  assert.deepEqual(p.pedidos[1], { idioma: 'SUB', excluidos: ['MP4Upload', 'Otro'], elegido: 'HLS' });
  await p.c.probarOtroServidor();
  assert.deepEqual(p.pedidos[2]!.excluidos, ['HLS']);
});

test('sin más servidores, la pantalla pasa a error', async () => {
  const p = preparar(new SinServidor('ninguno'));
  await p.c.probarOtroServidor();
  assert.equal(p.v.fase, 'error');
  assert.match(p.v.mensaje, /no hay otro disponible/);
});

test('si el servidor elegido a mano no sirve, el vídeo actual sigue', async () => {
  const p = preparar(new SinServidor('ninguno'));
  await p.c.elegirServidor('MP4Upload', ['HLS', 'MP4Upload']);
  assert.equal(p.v.fase, 'listo');
  assert.equal(p.v.playable?.servidor, 'HLS');
  assert.deepEqual(p.cargas, []);
  assert.deepEqual(p.avisos, ['MP4Upload no está disponible ahora para este episodio.']);
});

test('dos cambios a la vez: el segundo se ignora', async () => {
  const p = preparar('MP4Upload');
  await Promise.all([p.c.probarOtroServidor(), p.c.elegirServidor('Otro', ['HLS', 'Otro']), p.c.probarOtroServidor()]);
  assert.equal(p.pedidos.length, 1);
});

test('cambiar de idioma conserva el segundo y olvida los descartados', async () => {
  const p = preparar('MP4Upload', 'HLS', 'MP4Upload');
  await p.c.probarOtroServidor();
  await p.c.elegirIdioma('DUB');
  assert.deepEqual(p.cargas.at(-1), { servidor: 'HLS', inicio: 120 });
  assert.deepEqual(p.idiomas, ['DUB']);
  await p.c.probarOtroServidor();
  assert.deepEqual(p.pedidos[2], { idioma: 'DUB', excluidos: ['HLS'], elegido: undefined });
});

test('si el idioma nuevo falla, no cambia nada', async () => {
  const p = preparar(new Error('sin DUB'));
  await p.c.elegirIdioma('DUB');
  assert.deepEqual(p.idiomas, []);
  assert.equal(p.v.playable?.servidor, 'HLS');
  assert.equal(p.v.cambiandoIdioma, false);
  assert.match(p.avisos[0]!, /No se pudo cambiar a DUB/);
});

test('si la pantalla se cierra mientras resuelve, no carga nada', async () => {
  const p = preparar('MP4Upload');
  const cambio = p.c.probarOtroServidor();
  p.pantalla.viva = false;
  await cambio;
  assert.deepEqual(p.cargas, []);
});

test('el servidor se recuerda una vez por vídeo', async () => {
  const p = preparar('MP4Upload');
  p.c.videoAbierto();
  p.c.videoAbierto();
  await p.c.probarOtroServidor();
  p.c.videoAbierto();
  assert.deepEqual(p.recordados, ['HLS', 'MP4Upload']);
});
