import { test } from 'node:test';
import assert from 'node:assert/strict';
import { cambiarIdioma } from './idioma.ts';
import type { Playable } from '../../../core/src/index.ts';

const playable = { url: 'https://x/dub.m3u8', headers: {}, userAgent: 'ua' } as Playable;

test('cambiarIdioma resuelve primero y carga después, en la misma posición', async () => {
  const llamadas: string[] = [];
  const p = await cambiarIdioma({
    nuevo: 'DUB',
    posicion: 61.5,
    resolver: async (i) => (llamadas.push(`resolver ${i}`), playable),
    cargar: async (_p, inicio) => void llamadas.push(`cargar ${inicio}`),
  });
  assert.equal(p, playable);
  assert.deepEqual(llamadas, ['resolver DUB', 'cargar 61.5']);
});

test('cambiarIdioma no carga nada si el nuevo idioma no resuelve', async () => {
  let cargado = false;
  await assert.rejects(
    cambiarIdioma({
      nuevo: 'DUB',
      posicion: 10,
      resolver: async () => { throw new Error('sin DUB'); },
      cargar: async () => { cargado = true; },
    }),
    /sin DUB/,
  );
  assert.equal(cargado, false);
});
