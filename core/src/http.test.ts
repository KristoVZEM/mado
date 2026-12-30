import { test } from 'node:test';
import assert from 'node:assert/strict';
import { assertNoChallenge, createHttp, leerJson, UA } from './http.ts';
import { Desafio, FuenteCambio, SinConexion, SinRed } from './errors.ts';

test('una respuesta 200 pasa', () => {
  assert.doesNotThrow(() => assertNoChallenge(new Response('ok', { status: 200 })));
});

test('un 503 de Cloudflare sin cf-mitigated no es desafío', () => {
  const res = new Response('x', { status: 503, headers: { server: 'cloudflare' } });
  assert.doesNotThrow(() => assertNoChallenge(res));
});

test('un 403 servido por Cloudflare es un desafío', () => {
  const res = new Response('x', { status: 403, headers: { server: 'cloudflare' } });
  assert.throws(() => assertNoChallenge(res), Desafio);
});

test('un 403 con cf-mitigated es un desafío', () => {
  const res = new Response('x', { status: 403, headers: { 'cf-mitigated': 'challenge' } });
  assert.throws(() => assertNoChallenge(res), Desafio);
});

test('un 503 o 403 sin Cloudflare, y un 404, no son desafío', () => {
  assert.doesNotThrow(() => assertNoChallenge(new Response('x', { status: 503 })));
  assert.doesNotThrow(() => assertNoChallenge(new Response('x', { status: 403, headers: { server: 'nginx' } })));
  assert.doesNotThrow(() => assertNoChallenge(new Response('x', { status: 404 })));
});

// Reloj y espera falsos: sleep avanza el reloj y registra la espera.
function relojFalso() {
  let t = 10_000;
  const esperas: number[] = [];
  return {
    esperas,
    now: () => t,
    sleep: async (ms: number) => {
      esperas.push(ms);
      t += ms;
    },
  };
}

test('envía el user-agent y una señal de timeout', async () => {
  const reloj = relojFalso();
  let visto: RequestInit | undefined;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    fetch: async (_url, init) => {
      visto = init;
      return new Response('ok');
    },
  });
  await http.get('https://x.test/');
  assert.equal((visto?.headers as Record<string, string>)['user-agent'], UA);
  assert.ok(visto?.signal instanceof AbortSignal);
  assert.equal(http.userAgent, UA);
});

test('reintenta tras un error de red y devuelve la respuesta cuando llega', async () => {
  const reloj = relojFalso();
  let llamadas = 0;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 2,
    backoffMs: 100,
    fetch: async () => {
      llamadas++;
      if (llamadas === 1) throw new TypeError('fetch failed');
      return new Response('ok');
    },
  });
  const res = await http.get('https://x.test/');
  assert.equal(await res.text(), 'ok');
  assert.equal(llamadas, 2);
  assert.deepEqual(reloj.esperas, [100]);
});

test('agota los reintentos y lanza SinRed con la causa original', async () => {
  const reloj = relojFalso();
  let llamadas = 0;
  const original = new TypeError('fetch failed');
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 2,
    backoffMs: 100,
    fetch: async () => {
      llamadas++;
      throw original;
    },
  });
  await assert.rejects(http.get('https://x.test/'), (e: unknown) => {
    assert.ok(e instanceof SinRed);
    // No llegó ninguna respuesta: es un fallo de conexión, no un servidor que contesta mal.
    assert.ok(e instanceof SinConexion);
    assert.equal(e.cause, original);
    return true;
  });
  assert.equal(llamadas, 3);
  assert.deepEqual(reloj.esperas, [100, 200]);
});

test('un 5xx sin Cloudflare se reintenta y acaba en SinRed', async () => {
  const reloj = relojFalso();
  let llamadas = 0;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 1,
    backoffMs: 10,
    fetch: async () => {
      llamadas++;
      return new Response('x', { status: 502 });
    },
  });
  await assert.rejects(http.get('https://x.test/'), (e: unknown) => {
    assert.ok(e instanceof SinRed);
    // El servidor contestó (aunque mal): no es un fallo de conexión.
    assert.equal(e instanceof SinConexion, false);
    return true;
  });
  assert.equal(llamadas, 2);
});

test('un desafío de Cloudflare no se reintenta', async () => {
  const reloj = relojFalso();
  let llamadas = 0;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 3,
    fetch: async () => {
      llamadas++;
      return new Response('x', { status: 403, headers: { server: 'cloudflare' } });
    },
  });
  await assert.rejects(http.get('https://x.test/'), Desafio);
  assert.equal(llamadas, 1);
});

test('un 503 con server cloudflare se reintenta y acaba en SinRed', async () => {
  const reloj = relojFalso();
  let llamadas = 0;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 2,
    backoffMs: 10,
    fetch: async () => {
      llamadas++;
      return new Response('x', { status: 503, headers: { server: 'cloudflare' } });
    },
  });
  await assert.rejects(http.get('https://x.test/'), SinRed);
  assert.equal(llamadas, 3);
});

test('el timeout aborta una petición que no responde y lanza SinConexion', async () => {
  const reloj = relojFalso();
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 0,
    timeoutMs: 20,
    fetch: (_url, init) =>
      new Promise((_, rechazar) => {
        init!.signal!.addEventListener('abort', () => rechazar(init!.signal!.reason));
      }),
  });
  await assert.rejects(http.get('https://x.test/'), SinConexion);
});

test('el timeout puede ser una función que se consulta en cada petición', async () => {
  const reloj = relojFalso();
  const pedidos: number[] = [];
  let espera = 20;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 0,
    timeoutMs: () => {
      pedidos.push(espera);
      return espera;
    },
    fetch: (_url, init) =>
      new Promise((resolver, rechazar) => {
        if (espera === 20) init!.signal!.addEventListener('abort', () => rechazar(init!.signal!.reason));
        else resolver(new Response('ok'));
      }),
  });
  await assert.rejects(http.get('https://x.test/'), SinRed);
  espera = 5000; // un cambio en marcha vale para la petición siguiente, que ya no se aborta
  assert.equal((await http.get('https://x.test/')).status, 200);
  assert.deepEqual(pedidos, [20, 5000]);
});

test('un 404 se devuelve tal cual, sin reintentos', async () => {
  const reloj = relojFalso();
  let llamadas = 0;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 3,
    fetch: async () => {
      llamadas++;
      return new Response('no', { status: 404 });
    },
  });
  const res = await http.get('https://x.test/');
  assert.equal(res.status, 404);
  assert.equal(llamadas, 1);
});

test('el limitador separa las peticiones simultáneas por gapMs', async () => {
  const reloj = relojFalso();
  const http = createHttp({ ...reloj, gapMs: 1500, fetch: async () => new Response('ok') });
  await Promise.all([http.get('https://x.test/1'), http.get('https://x.test/2'), http.get('https://x.test/3')]);
  assert.deepEqual(reloj.esperas, [1500, 1500]);
});

test('leerJson devuelve el JSON de una respuesta 2xx', async () => {
  assert.deepEqual(await leerJson(new Response('{"a":1}'), 'prueba'), { a: 1 });
});

test('leerJson lanza FuenteCambio si no es 2xx o no es JSON', async () => {
  await assert.rejects(leerJson(new Response('x', { status: 404 }), 'prueba'), FuenteCambio);
  await assert.rejects(leerJson(new Response('<html>', { status: 200 }), 'prueba'), FuenteCambio);
});

test('leerJson lanza SinRed si falla la lectura del cuerpo', async () => {
  const cuerpo = new ReadableStream({ start: (c) => c.error(new Error('abortado')) });
  await assert.rejects(leerJson(new Response(cuerpo), 'prueba'), SinRed);
});

test('los mensajes de error no incluyen el query de la URL', async () => {
  const url = 'https://x.test/master.m3u8?t=SECRETO';
  const fallos = [
    async () => {
      throw new TypeError('fetch failed');
    },
    async () => new Response('x', { status: 502 }),
  ];
  for (const fetchFalso of fallos) {
    const http = createHttp({ ...relojFalso(), gapMs: 0, retries: 1, backoffMs: 10, fetch: fetchFalso });
    await assert.rejects(http.get(url), (e: unknown) => {
      assert.ok(e instanceof SinRed);
      assert.ok(!e.message.includes('SECRETO'));
      assert.ok(e.message.includes('x.test/master.m3u8'));
      return true;
    });
  }
});

test('el mensaje del desafío no incluye el query de la URL', async () => {
  const http = createHttp({
    ...relojFalso(),
    gapMs: 0,
    fetch: async () => {
      const res = new Response('x', { status: 403, headers: { 'cf-mitigated': 'challenge' } });
      Object.defineProperty(res, 'url', { value: 'https://x.test/a?t=SECRETO' });
      return res;
    },
  });
  await assert.rejects(http.get('https://x.test/a?t=SECRETO'), (e: unknown) => {
    assert.ok(e instanceof Desafio);
    assert.ok(!e.message.includes('SECRETO'));
    assert.ok(e.message.includes('x.test/a'));
    return true;
  });
});

test('una petición de prioridad alta pasa por delante de las de fondo que esperan su turno', async () => {
  const reloj = relojFalso();
  const orden: string[] = [];
  const http = createHttp({
    ...reloj,
    gapMs: 1500,
    fetch: async (url) => {
      orden.push(String(url));
      return new Response('ok');
    },
  });
  const fondo = http.conPrioridad('baja');
  const pedidas = [fondo.get('https://x.test/f1'), fondo.get('https://x.test/f2'), fondo.get('https://x.test/f3')];
  const alta = http.get('https://x.test/alta');
  await Promise.all([...pedidas, alta]);
  // La primera de fondo ya había salido; la alta se cuela antes de las que seguían esperando.
  assert.deepEqual(orden, ['https://x.test/f1', 'https://x.test/alta', 'https://x.test/f2', 'https://x.test/f3']);
});

test('la prioridad no acorta la pausa: entre dos peticiones, de cualquier prioridad, pasan al menos gapMs', async () => {
  // Un reloj que avanza al acabar la espera, no antes: así la hora de salida de cada petición se anota antes de que corra
  // la pausa de la siguiente, como en la realidad.
  let t = 10_000;
  const reloj = {
    now: () => t,
    sleep: async (ms: number) => {
      await Promise.resolve();
      t += ms;
    },
  };
  const salidas: number[] = [];
  const http = createHttp({
    ...reloj,
    gapMs: 1500,
    fetch: async () => {
      salidas.push(reloj.now());
      return new Response('ok');
    },
  });
  const fondo = http.conPrioridad('baja');
  await Promise.all([fondo.get('https://x.test/1'), http.get('https://x.test/2'), fondo.get('https://x.test/3'), http.get('https://x.test/4')]);
  assert.equal(salidas.length, 4);
  for (let i = 1; i < salidas.length; i++) assert.ok(salidas[i] - salidas[i - 1] >= 1500, `entre ${i - 1} y ${i}: ${salidas[i] - salidas[i - 1]}`);
});

test('la vista de fondo comparte la pausa con la principal', async () => {
  const reloj = relojFalso();
  const http = createHttp({ ...reloj, gapMs: 1500, fetch: async () => new Response('ok') });
  await http.conPrioridad('baja').get('https://x.test/fondo');
  await http.get('https://x.test/alta');
  assert.deepEqual(reloj.esperas, [1500]);
});

test('sin otras peticiones a la vista, una de prioridad alta sale al momento', async () => {
  const reloj = relojFalso();
  const http = createHttp({ ...reloj, gapMs: 1500, fetch: async () => new Response('ok') });
  await http.get('https://x.test/sola');
  assert.deepEqual(reloj.esperas, []);
});

test('una petición de fondo que se reintenta conserva su prioridad en cada intento', async () => {
  const reloj = relojFalso();
  const orden: string[] = [];
  let intentos = 0;
  const http = createHttp({
    ...reloj,
    gapMs: 1500,
    retries: 1,
    backoffMs: 0,
    fetch: async (url) => {
      orden.push(String(url));
      if (String(url).endsWith('/fondo') && intentos++ === 0) throw new TypeError('fallo de red');
      return new Response('ok');
    },
  });
  const fondo = http.conPrioridad('baja').get('https://x.test/fondo');
  const alta = http.get('https://x.test/alta');
  await Promise.all([fondo, alta]);
  // El primer intento de fondo salió antes que la alta; su reintento, de fondo, va detrás de la alta si esta sigue esperando.
  assert.equal(orden[0], 'https://x.test/fondo');
  assert.equal(orden.filter((u) => u.endsWith('/fondo')).length, 2);
  assert.ok(orden.indexOf('https://x.test/alta') < orden.lastIndexOf('https://x.test/fondo'));
});

test('alFallarIntento avisa de cada intento fallido por red, también de los que se reintentan, con su prioridad', async () => {
  const reloj = relojFalso();
  const avisos: [string, string][] = [];
  let llamadas = 0;
  const http = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 2,
    backoffMs: 0,
    alFallarIntento: (e, prioridad) => avisos.push([e.name, prioridad]),
    fetch: async () => {
      llamadas++;
      if (llamadas === 1) throw new TypeError('connect timeout');
      if (llamadas === 2) return new Response('x', { status: 502 });
      return new Response('ok');
    },
  });
  const res = await http.conPrioridad('baja').get('https://x.test/');
  assert.equal(res.status, 200);
  // El primero no llegó a conectar (SinConexion); el segundo contestó con un 5xx (SinRed). El tercero salió bien.
  assert.deepEqual(avisos, [
    ['SinConexion', 'baja'],
    ['SinRed', 'baja'],
  ]);
});

test('alFallarIntento no avisa de un desafío, y si lanza no rompe la petición', async () => {
  const reloj = relojFalso();
  let avisos = 0;
  const conDesafio = createHttp({
    ...reloj,
    gapMs: 0,
    alFallarIntento: () => avisos++,
    fetch: async () => new Response('x', { status: 403, headers: { server: 'cloudflare' } }),
  });
  await assert.rejects(conDesafio.get('https://x.test/'), Desafio);
  assert.equal(avisos, 0);

  let llamadas = 0;
  const conOyenteRoto = createHttp({
    ...reloj,
    gapMs: 0,
    retries: 1,
    backoffMs: 0,
    alFallarIntento: () => {
      throw new Error('oyente roto');
    },
    fetch: async () => {
      if (llamadas++ === 0) throw new TypeError('fallo de red');
      return new Response('ok');
    },
  });
  assert.equal((await conOyenteRoto.get('https://x.test/')).status, 200);
});

test('la pausa es por servidor: pedir a otro no espera, repetir en el mismo sí', async () => {
  const reloj = relojFalso();
  const pedidas: [string, number][] = [];
  const http = createHttp({
    ...reloj,
    gapMs: 1500,
    fetch: async (url) => {
      pedidas.push([new URL(String(url)).host, reloj.now()]);
      return new Response('ok');
    },
  });
  await http.get('https://a.test/1');
  await http.get('https://b.test/1');
  assert.deepEqual(reloj.esperas, []);
  await http.get('https://a.test/2');
  assert.deepEqual(reloj.esperas, [1500]);
  assert.deepEqual(pedidas, [['a.test', 10_000], ['b.test', 10_000], ['a.test', 11_500]]);
});
