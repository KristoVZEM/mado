import assert from 'node:assert/strict';
import { test } from 'node:test';
import { avisoDeCola, avisoTerminadas } from './avisosDescargas.ts';

test('solo avisan los motivos que paran la cola y no se arreglan solos', () => {
  assert.equal(avisoDeCola(null), null);
  assert.equal(avisoDeCola('sin_red'), null);
  assert.equal(avisoDeCola('servidor'), null);
  assert.deepEqual(avisoDeCola('bloqueo')?.titulo, 'Descargas en pausa · Bloqueo');
  assert.ok(avisoDeCola('disco'));
  assert.equal(avisoDeCola('sin_carpeta')?.detalle, 'No se encuentra la carpeta de descargas.');
});

test('el aviso de terminadas cuenta los episodios', () => {
  assert.equal(avisoTerminadas(1).detalle, '1 episodio listo para ver sin conexión.');
  assert.equal(avisoTerminadas(11).detalle, '11 episodios listos para ver sin conexión.');
});
