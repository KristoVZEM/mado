import assert from 'node:assert/strict';
import { test } from 'node:test';
import { respondeInternet, URL_SONDA } from './sondaRed.ts';

test('responde si AniList contesta, y pregunta lo mínimo por POST', async () => {
  const pedidas: [string, RequestInit | undefined][] = [];
  const ok = await respondeInternet({
    fetch: async (url, init) => {
      pedidas.push([String(url), init]);
      return new Response('{"data":{"__typename":"Query"}}', { status: 200 });
    },
  });
  assert.equal(ok, true);
  assert.equal(pedidas.length, 1);
  assert.equal(pedidas[0]![0], URL_SONDA);
  assert.equal(pedidas[0]![1]?.method, 'POST');
  assert.ok(pedidas[0]![1]?.signal, 'sin señal de tiempo máximo');
});

test('cualquier respuesta HTTP, aunque sea un error, prueba que hay conexión', async () => {
  for (const status of [400, 429, 503]) {
    assert.equal(await respondeInternet({ fetch: async () => new Response('x', { status }) }), true, `HTTP ${status}`);
  }
});

test('si la petición falla o caduca, no responde (y no lanza)', async () => {
  assert.equal(
    await respondeInternet({
      fetch: async () => {
        throw new TypeError('error sending request');
      },
    }),
    false,
  );
  const caduca = await respondeInternet({
    timeoutMs: 10,
    fetch: (_url, init) =>
      new Promise((_, rechazar) => init!.signal!.addEventListener('abort', () => rechazar(init!.signal!.reason))),
  });
  assert.equal(caduca, false);
});

test('espera su turno en el limitador antes de preguntar; si el turno falla, no responde', async () => {
  const orden: string[] = [];
  await respondeInternet({
    esperarTurno: async () => {
      orden.push('turno');
    },
    fetch: async () => {
      orden.push('fetch');
      return new Response('x');
    },
  });
  assert.deepEqual(orden, ['turno', 'fetch']);
  const sinTurno = await respondeInternet({
    esperarTurno: async () => {
      throw new Error('x');
    },
    fetch: async () => new Response('x'),
  });
  assert.equal(sinTurno, false);
});
