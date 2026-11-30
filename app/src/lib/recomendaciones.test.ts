import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { RecomendacionAnilist } from '../../../core/src/index.ts';
import { MAX_RECOMENDACIONES, filtrarRecomendaciones } from './recomendaciones.ts';

const rec = (anilistId: number, valoracion = 10): RecomendacionAnilist => ({ anilistId, titulo: `Obra ${anilistId}`, portada: null, valoracion });

test('quita la propia obra, las que ya salen en Relacionadas y las repetidas, y respeta el orden', () => {
  const r = filtrarRecomendaciones([rec(5), rec(1), rec(146722), rec(7), rec(5)], { anilistId: 1, relaciones: [{ anilistId: 146722 }] });
  assert.deepEqual(r.map((x) => x.anilistId), [5, 7]);
});

test('quita las que la comunidad no respalda (valoración 0 o negativa)', () => {
  assert.deepEqual(filtrarRecomendaciones([rec(2, 0), rec(3, -4), rec(4, 1)], { anilistId: 1, relaciones: [] }).map((x) => x.anilistId), [4]);
});

test(`como máximo ${MAX_RECOMENDACIONES}`, () => {
  const muchas = Array.from({ length: 12 }, (_, i) => rec(100 + i));
  assert.equal(filtrarRecomendaciones(muchas, { anilistId: 1, relaciones: [] }).length, MAX_RECOMENDACIONES);
});
