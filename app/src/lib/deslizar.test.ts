import assert from 'node:assert/strict';
import { test } from 'node:test';
import { crearDeslizar } from './deslizar.ts';

const punto = (clientX: number, clientY = 100) => ({ clientX, clientY });

function montar() {
  const pasos: number[] = [];
  let parados = 0;
  const d = crearDeslizar((s) => pasos.push(s));
  const clic = { stopPropagation: () => parados++, preventDefault: () => {} };
  return { d, pasos, clic, parados: () => parados };
}

test('hacia la izquierda pasa a la siguiente y hacia la derecha a la anterior', () => {
  const { d, pasos } = montar();
  d.baja(punto(300));
  d.sube(punto(200));
  d.baja(punto(100));
  d.sube(punto(200));
  assert.deepEqual(pasos, [1, -1]);
});

test('un toque, un gesto corto o uno en vertical no cambian nada', () => {
  const { d, pasos } = montar();
  d.baja(punto(300));
  d.sube(punto(302));
  d.baja(punto(300));
  d.sube(punto(265));
  d.baja(punto(300, 100));
  d.sube(punto(240, 200));
  assert.deepEqual(pasos, []);
});

test('si el sistema se queda con el gesto, levantar el dedo no cuenta', () => {
  const { d, pasos } = montar();
  d.baja(punto(300));
  d.cancela();
  d.sube(punto(100));
  assert.deepEqual(pasos, []);
});

test('el clic que cierra un deslizamiento se descarta, y el siguiente toque ya no', () => {
  const { d, clic, parados } = montar();
  d.baja(punto(300));
  d.sube(punto(200));
  d.filtra(clic);
  assert.equal(parados(), 1);
  d.baja(punto(300));
  d.sube(punto(300));
  d.filtra(clic);
  assert.equal(parados(), 1);
});
