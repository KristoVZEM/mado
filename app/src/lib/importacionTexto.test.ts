import assert from 'node:assert/strict';
import { test } from 'node:test';
import { textoImportacion, textoNoAnadidas, textoPorBuscar, type EstadoImportacion } from './importacionTexto.ts';

const estado = (o: Partial<EstadoImportacion>): EstadoImportacion => ({ total: 244, hechas: 244, anadidas: 230, noAnadidas: 14, fin: 'completa', ...o });

test('en marcha dice por dónde va', () => {
  assert.equal(textoImportacion(estado({ fin: null, hechas: 80 })), 'Trayendo tu lista: 80 de 244.');
});

test('al terminar dice cuántas añadió, y nada si no hubo ninguna', () => {
  assert.equal(textoImportacion(estado({})), 'Se añadieron 230 series.');
  assert.equal(textoImportacion(estado({ anadidas: 1 })), 'Se añadió 1 serie.');
  assert.equal(textoImportacion(estado({ anadidas: 0 })), null);
});

test('si se paró dice cuántas quedan', () => {
  assert.equal(
    textoImportacion(estado({ fin: 'incompleta', hechas: 184, anadidas: 170 })),
    'Se añadieron 170 series. Quedan 60 series por buscar. Mado seguirá más tarde.',
  );
  assert.equal(
    textoImportacion(estado({ fin: 'incompleta', hechas: 243, anadidas: 0 })),
    'Queda 1 serie por buscar. Mado seguirá más tarde.',
  );
});

test('no añadidas y por buscar, en singular y en plural', () => {
  assert.equal(textoNoAnadidas(14), '14 series de tu lista no se añadieron.');
  assert.equal(textoNoAnadidas(1), '1 serie de tu lista no se añadió.');
  assert.equal(textoPorBuscar(244), 'Se buscarán 244 series de tu lista que no están en este equipo.');
  assert.equal(textoPorBuscar(1), 'Se buscará 1 serie de tu lista que no está en este equipo.');
});
