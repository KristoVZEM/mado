import assert from 'node:assert/strict';
import { test } from 'node:test';
import { anadirCorregidos, leerCorregidos } from './vinculosCorregidos.ts';

test('leerCorregidos: ausente, roto o con forma rara da lista vacía; filtra elementos inválidos', () => {
  assert.deepEqual(leerCorregidos(null), []);
  assert.deepEqual(leerCorregidos('{roto'), []);
  assert.deepEqual(leerCorregidos('{}'), []);
  const bueno = { aid: 1, titulo: 'Bokura no', antes: { anilistId: 2, titulo: 'Bokura no Hero' }, despues: { anilistId: 1690, titulo: 'Bokurano' }, en: 5 };
  assert.deepEqual(leerCorregidos(JSON.stringify([bueno, { aid: 'x' }, null])), [bueno]);
});

test('anadirCorregidos: las nuevas primero y una sola fila por serie (gana la nueva)', () => {
  const f = (aid: number, en: number) => ({ aid, titulo: `S${aid}`, antes: { anilistId: 1, titulo: 'a' }, despues: { anilistId: 2, titulo: 'b' }, en });
  assert.deepEqual(anadirCorregidos([f(1, 1), f(2, 1)], [f(2, 9), f(3, 9)]).map((x) => [x.aid, x.en]), [[2, 9], [3, 9], [1, 1]]);
});
