import assert from 'node:assert/strict';
import { test } from 'node:test';
import { conLimite } from './limite.ts';

test('conLimite: lo que responde a tiempo pasa tal cual', async () => {
  assert.equal(await conLimite(Promise.resolve(5), 50), 5);
});

test('conLimite: lo que no responde a tiempo rechaza', async () => {
  await assert.rejects(conLimite(new Promise<number>(() => {}), 20), /a tiempo/);
});

test('conLimite: propaga el rechazo propio', async () => {
  await assert.rejects(conLimite(Promise.reject(new Error('mal')), 50), /mal/);
});
