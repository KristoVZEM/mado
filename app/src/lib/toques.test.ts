import { test } from 'node:test';
import assert from 'node:assert/strict';
import { crearToques, zonaDe } from './toques.ts';

/** Con un reloj a mano: `vence()` cumple la espera en marcha. */
function preparar() {
  const hecho: string[] = [];
  let pendiente: (() => void) | null = null;
  const toques = crearToques({
    alternar: () => hecho.push('alternar'),
    saltar: (s, veces) => hecho.push(`${s > 0 ? '+' : '-'}${veces}`),
    esperar: (f) => (pendiente = f),
    olvidar: () => (pendiente = null),
  });
  return { hecho, toques, vence: () => pendiente?.() };
}

test('los lados son el tercio de fuera', () => {
  assert.deepEqual([10, 500, 990].map((x) => zonaDe(x, 1000)), ['izquierda', 'centro', 'derecha']);
  assert.equal(zonaDe(10, 0), 'centro');
});

test('un toque en el centro alterna los controles al momento, y otro los vuelve a alternar', () => {
  const { hecho, toques } = preparar();
  toques.tocar('centro');
  toques.tocar('centro');
  assert.deepEqual(hecho, ['alternar', 'alternar']);
});

test('un toque suelto en un lado alterna al vencer la espera', () => {
  const { hecho, toques, vence } = preparar();
  toques.tocar('derecha');
  assert.deepEqual(hecho, []);
  vence();
  assert.deepEqual(hecho, ['alternar']);
});

test('dos toques en un lado saltan sin alternar, y los siguientes suman', () => {
  const { hecho, toques, vence } = preparar();
  toques.tocar('derecha');
  toques.tocar('derecha');
  toques.tocar('derecha');
  vence();
  assert.deepEqual(hecho, ['+1', '+2']);
});

test('después de un salto, un toque suelto vuelve a alternar', () => {
  const { hecho, toques, vence } = preparar();
  toques.tocar('izquierda');
  toques.tocar('izquierda');
  vence();
  toques.tocar('izquierda');
  vence();
  assert.deepEqual(hecho, ['-1', 'alternar']);
});

test('un toque en cada lado son dos toques sueltos, no un salto', () => {
  const { hecho, toques, vence } = preparar();
  toques.tocar('izquierda');
  toques.tocar('derecha');
  vence();
  assert.deepEqual(hecho, ['alternar', 'alternar']);
});

test('al terminar no queda nada pendiente', () => {
  const { hecho, toques, vence } = preparar();
  toques.tocar('derecha');
  toques.terminar();
  vence();
  assert.deepEqual(hecho, []);
});
