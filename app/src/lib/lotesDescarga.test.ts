import assert from 'node:assert/strict';
import { test } from 'node:test';
import { estimar, lote } from './lotesDescarga.ts';

test('Todo salta lo que ya tiene fila y respeta el orden', () => {
  assert.deepEqual(lote([1, 2, 3, 4], new Set([2]), null), [1, 3, 4]);
  assert.deepEqual(lote([4, 3, 2, 1], new Set(), null), [4, 3, 2, 1]);
});

test('Desde N incluye N y lo posterior', () => {
  assert.deepEqual(lote([1, 2, 3, 4, 12.5], new Set([4]), 3), [3, 12.5]);
  assert.deepEqual(lote([1, 2], new Set(), 5), []);
});

test('estimar con la duración de AniList, como tope; sin duración, null', () => {
  assert.equal(estimar(8, 24), 'hasta 2,6 GB');
  assert.equal(estimar(1, 24), 'hasta 336 MB');
  assert.equal(estimar(8, null), null);
  assert.equal(estimar(8, undefined), null);
  assert.equal(estimar(0, 24), null);
});
