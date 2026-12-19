import assert from 'node:assert/strict';
import { test } from 'node:test';
import { decidirOrigen } from './origenReproduccion.ts';

const c = (idioma: 'SUB' | 'DUB', falta: boolean | null = false) => ({ estado: 'completa' as const, idioma, falta });

test('mismo idioma y archivo presente: local', () => {
  assert.deepEqual(decidirOrigen(c('SUB'), 'SUB', undefined), { tipo: 'local' });
});

test('otro idioma: streaming con la descarga como alternativa', () => {
  assert.deepEqual(decidirOrigen(c('DUB'), 'SUB', undefined), { tipo: 'stream', alternativaLocal: 'DUB' });
});

test('desde la pantalla Descargas se fuerza la descarga aunque el idioma no coincida', () => {
  assert.deepEqual(decidirOrigen(c('DUB'), 'SUB', 'local'), { tipo: 'local' });
});

test('«Ver en streaming» salta la descarga y no la ofrece', () => {
  assert.deepEqual(decidirOrigen(c('SUB'), 'SUB', 'stream'), { tipo: 'stream', alternativaLocal: null });
  assert.deepEqual(decidirOrigen(c('DUB'), 'SUB', 'stream'), { tipo: 'stream', alternativaLocal: null });
});

test('falta el archivo, raíz sin respuesta o no completa: streaming sin alternativa', () => {
  assert.deepEqual(decidirOrigen(c('SUB', true), 'SUB', undefined), { tipo: 'stream', alternativaLocal: null });
  assert.deepEqual(decidirOrigen(c('SUB', null), 'SUB', 'local'), { tipo: 'stream', alternativaLocal: null });
  assert.deepEqual(decidirOrigen({ estado: 'descargando', idioma: 'SUB', falta: false }, 'SUB', undefined), {
    tipo: 'stream',
    alternativaLocal: null,
  });
  assert.deepEqual(decidirOrigen(undefined, 'SUB', 'local'), { tipo: 'stream', alternativaLocal: null });
});
