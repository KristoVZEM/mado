import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Playable } from '../../../core/src/index.ts';
import { crearPreparado, tocaPreparar } from './preparado.ts';

const P: Playable = { url: 'https://x.test/v', headers: {}, userAgent: 'ua', servidor: 'HLS' };

function montar(resolver: () => Promise<Playable> = async () => P) {
  const reloj = { t: 0 };
  let pedidas = 0;
  const p = crearPreparado({ resolver: () => (pedidas++, resolver()), ahora: () => reloj.t });
  return { p, reloj, pedidas: () => pedidas };
}

test('lo preparado se entrega una sola vez, y solo para ese episodio e idioma', async () => {
  const { p, pedidas } = montar();
  p.preparar('serie', 2, 'SUB');
  p.preparar('serie', 2, 'SUB');
  assert.equal(pedidas(), 1);
  assert.equal(await p.tomar('serie', 3, 'SUB', undefined), null);
  assert.equal(await p.tomar('serie', 2, 'DUB', undefined), null);
  assert.deepEqual(await p.tomar('serie', 2, 'SUB', undefined), P);
  assert.equal(await p.tomar('serie', 2, 'SUB', undefined), null);
});

test('caduca a los 5 minutos', async () => {
  const { p, reloj } = montar();
  p.preparar('serie', 2, 'SUB');
  reloj.t = 5 * 60_000;
  assert.equal(await p.tomar('serie', 2, 'SUB', undefined), null);
});

test('si se prefiere otro servidor, no vale', async () => {
  const { p } = montar();
  p.preparar('serie', 2, 'SUB');
  assert.equal(await p.tomar('serie', 2, 'SUB', 'MP4Upload'), null);
});

test('si no se pudo preparar, se resuelve como siempre', async () => {
  const { p } = montar(async () => Promise.reject(new Error('sin red')));
  p.preparar('serie', 2, 'SUB');
  assert.equal(await p.tomar('serie', 2, 'SUB', undefined), null);
});

test('toca preparar en los dos últimos minutos', () => {
  assert.equal(tocaPreparar(1000, 1440), false);
  assert.equal(tocaPreparar(1320, 1440), true);
  assert.equal(tocaPreparar(0, 0), false);
  assert.equal(tocaPreparar(10, 50), false, 'un clip corto no');
});
