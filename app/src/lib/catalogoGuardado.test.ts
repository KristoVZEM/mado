import assert from 'node:assert/strict';
import { test } from 'node:test';
import { leerFilas, textoDeFilas } from './catalogoGuardado.ts';

const S = (aid: number) => ({ aid, slug: `s-${aid}`, title: `Serie ${aid}` });

test('lo que se guarda se vuelve a leer igual', () => {
  assert.deepEqual(leerFilas(textoDeFilas({ populares: [S(1)], recientes: [S(2)] })), { populares: [S(1)], recientes: [S(2)] });
});

test('solo se guarda la primera página de cada fila', () => {
  const muchas = Array.from({ length: 60 }, (_, i) => S(i + 1));
  assert.equal(leerFilas(textoDeFilas({ populares: muchas })).populares?.length, 20);
});

test('lo ausente, roto o con otra forma se ignora', () => {
  assert.deepEqual(leerFilas(null), {});
  assert.deepEqual(leerFilas('{roto'), {});
  assert.deepEqual(leerFilas('[]'), {});
  assert.deepEqual(leerFilas(JSON.stringify({ populares: 'x', recientes: [], otra: [S(1)] })), {});
  assert.deepEqual(leerFilas(JSON.stringify({ populares: [S(1), { aid: '2' }, null] })), { populares: [S(1)] });
});
