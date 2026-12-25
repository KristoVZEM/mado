import { test } from 'node:test';
import assert from 'node:assert/strict';
import { crearGuardado } from './guardado.ts';

function preparar(guardar: () => Promise<void> = async () => {}) {
  const video = { posicion: 0, duracion: 1000, velocidad: 1 };
  const reloj = { ms: 0 };
  const guardados: number[] = [];
  const fallos: unknown[] = [];
  let vistos = 0;
  const g = crearGuardado({
    video: () => video,
    guardar: (posicion) => (guardados.push(posicion), guardar()),
    marcarVisto: async () => void vistos++,
    alFallar: (e) => fallos.push(e),
    ahora: () => reloj.ms,
  });
  return { g, video, reloj, guardados, fallos, vistos: () => vistos };
}

test('guarda cada 10 s, no en cada avance', async () => {
  const { g, video, reloj, guardados } = preparar();
  g.empezarEn(100);
  for (const s of [3, 9, 10, 12, 20]) {
    reloj.ms = s * 1000;
    video.posicion = 100 + s;
    await g.guardar();
  }
  assert.deepEqual(guardados, [110, 120]);
});

test('con forzar guarda aunque no toque', async () => {
  const { g, video, guardados } = preparar();
  g.empezarEn(100);
  video.posicion = 101;
  await g.guardar(true);
  assert.deepEqual(guardados, [101]);
});

test('sin duración o en el segundo 0 no guarda ni forzando', async () => {
  const { g, video, guardados } = preparar();
  await g.guardar(true);
  Object.assign(video, { posicion: 50, duracion: 0 });
  await g.guardar(true);
  assert.deepEqual(guardados, []);
});

test('marca visto una sola vez y desde entonces no guarda', async () => {
  const { g, video, guardados, vistos } = preparar();
  video.posicion = 900;
  g.marcarVisto();
  g.marcarVisto();
  await g.guardar(true);
  assert.equal(vistos(), 1);
  assert.deepEqual(guardados, []);
});

test('un fallo de la base se comunica y no rompe la reproducción', async () => {
  const { g, video, fallos } = preparar(async () => { throw new Error('disco'); });
  video.posicion = 50;
  await g.guardar(true);
  assert.equal(fallos.length, 1);
});
