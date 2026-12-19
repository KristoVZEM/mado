import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Desafio, FuenteCambio, SinConexion, SinRed, SinServidor } from '../../../core/src/errors.ts';
import { responder, type PeticionResolver } from './resolutorDescargas.ts';

const P: PeticionResolver = { id: 7, aid: 1, numero: 3, idioma: 'SUB', slug: 'frieren', preferido: 'HLS' };
const ok = { url: 'https://player.zilla-networks.com/m3u8/ab', headers: {}, userAgent: 'UA', servidor: 'HLS' };

test('devuelve url, servidor y agente, y pide primero el servidor de la fila', async () => {
  let pedido: unknown[] = [];
  const r = await responder(P, { resolver: async (...a) => { pedido = a; return ok; }, hayInternet: async () => true });
  assert.deepEqual(r, { id: 7, url: ok.url, servidor: 'HLS', userAgent: 'UA' });
  assert.deepEqual(pedido, ['frieren', 3, 'SUB', 'HLS']);
});

test('sin respuesta con internet es bloqueo; sin internet es sin_red', async () => {
  const falla = async () => { throw new SinConexion('x'); };
  assert.equal((await responder(P, { resolver: falla, hayInternet: async () => true })).error, 'bloqueo');
  assert.equal((await responder(P, { resolver: falla, hayInternet: async () => false })).error, 'sin_red');
  const falla2 = async () => { throw new SinRed('x'); };
  assert.equal((await responder(P, { resolver: falla2, hayInternet: async () => false })).error, 'sin_red');
});

test('un 5xx (el servidor contestó) con internet es servidor, no bloqueo', async () => {
  const falla = async () => { throw new SinRed('503'); };
  assert.equal((await responder(P, { resolver: falla, hayInternet: async () => true })).error, 'servidor');
});

test('sin servidor porque todos fallaron por la red se clasifica como la red', async () => {
  const con = (causas: Error[], internet: boolean) =>
    responder(P, { resolver: async () => { throw new SinServidor('x', causas); }, hayInternet: async () => internet });
  assert.equal((await con([new SinConexion('a'), new SinRed('b')], true)).error, 'bloqueo');
  assert.equal((await con([new SinConexion('a')], false)).error, 'sin_red');
  assert.equal((await con([new SinRed('a')], true)).error, 'servidor');
  assert.equal((await con([new SinConexion('a'), new FuenteCambio('b')], true)).error, 'sin_servidor');
});

test('desafío es bloqueo; sin servidor y fuente cambiada se distinguen', async () => {
  const con = (e: Error) => responder(P, { resolver: async () => { throw e; }, hayInternet: async () => true });
  assert.equal((await con(new Desafio('x'))).error, 'bloqueo');
  assert.equal((await con(new SinServidor('x', []))).error, 'sin_servidor');
  assert.equal((await con(new FuenteCambio('x'))).error, 'fuente_cambio');
  assert.equal((await con(new Error('raro'))).error, 'fuente_cambio');
});

test('sin preferido no pasa servidor', async () => {
  let pedido: unknown[] = [];
  await responder({ ...P, preferido: null }, { resolver: async (...a) => { pedido = a; return ok; }, hayInternet: async () => true });
  assert.deepEqual(pedido, ['frieren', 3, 'SUB', undefined]);
});
