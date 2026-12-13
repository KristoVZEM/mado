import assert from 'node:assert/strict';
import { test } from 'node:test';
import { conTopeDeConexion, TOPE_CONEXION_MS } from './conexion.ts';

test('cada petición lleva el tope de conexión y conserva el resto de opciones', async () => {
  const recibidas: unknown[] = [];
  const f = conTopeDeConexion(async (_url, init) => {
    recibidas.push(init);
    return new Response('ok');
  });
  const senal = AbortSignal.timeout(1000);
  await f('https://x.test/', { headers: { a: 'b' }, signal: senal });
  assert.deepEqual(recibidas[0], { headers: { a: 'b' }, signal: senal, connectTimeout: TOPE_CONEXION_MS });
  await f('https://x.test/');
  assert.deepEqual(recibidas[1], { connectTimeout: TOPE_CONEXION_MS });
});

test('un tope propio de la petición manda sobre el de por defecto', async () => {
  let tope: number | undefined;
  const f = conTopeDeConexion(async (_url, init) => {
    tope = init?.connectTimeout;
    return new Response('ok');
  }, 3000);
  await f('https://x.test/');
  assert.equal(tope, 3000);
  await (f as (u: string, i: object) => Promise<Response>)('https://x.test/', { connectTimeout: 9000 });
  assert.equal(tope, 9000);
});

test('el tope es de pocos segundos: mucho menos que la espera más corta de Ajustes (10 s)', () => {
  assert.ok(TOPE_CONEXION_MS >= 3000 && TOPE_CONEXION_MS < 10_000);
});
