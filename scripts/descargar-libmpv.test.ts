import { after, test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { archivosDe, descargar, leerOpciones, sha256, type Manifiesto } from './descargar-libmpv.ts';

const DATOS = Buffer.from('contenido de una biblioteca de prueba');
const HASH = createHash('sha256').update(DATOS).digest('hex');
const DIRECCION = 'https://ejemplo.test/lib.dll.gz';

const creadas: string[] = [];

/** Carpeta temporal nueva; todas se borran al acabar el archivo, pase lo que pase en cada prueba. */
function carpeta(): string {
  const dir = mkdtempSync(join(tmpdir(), 'mado-libmpv-'));
  creadas.push(dir);
  return dir;
}

after(() => {
  for (const dir of creadas) rmSync(dir, { recursive: true, force: true });
});

function respuesta(cuerpo: Uint8Array, estado = 200): typeof fetch {
  return (async () => new Response(cuerpo, { status: estado })) as typeof fetch;
}

test('sha256 devuelve el hash en hexadecimal', () => {
  assert.equal(sha256(DATOS), HASH);
});

test('descarga, descomprime, verifica el hash y deja el archivo', async () => {
  const dir = carpeta();
  const r = await descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, respuesta(gzipSync(DATOS)));
  assert.equal(r, 'descargado');
  assert.deepEqual(readFileSync(join(dir, 'lib.dll')), DATOS);
  assert.deepEqual(readdirSync(dir), ['lib.dll'], 'no queda ningún temporal');
});

test('crea la carpeta de destino si no existe', async () => {
  const dir = join(carpeta(), 'a', 'b');
  await descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, respuesta(gzipSync(DATOS)));
  assert.ok(existsSync(join(dir, 'lib.dll')));
});

test('omite la descarga si el archivo ya tiene el hash esperado', async () => {
  const dir = carpeta();
  writeFileSync(join(dir, 'lib.dll'), DATOS);
  let llamadas = 0;
  const pedir = (async () => {
    llamadas++;
    return new Response('x');
  }) as typeof fetch;
  const r = await descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, pedir);
  assert.equal(r, 'omitido');
  assert.equal(llamadas, 0);
});

test('reemplaza un archivo que existe pero con otro contenido', async () => {
  const dir = carpeta();
  writeFileSync(join(dir, 'lib.dll'), 'versión vieja');
  const r = await descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, respuesta(gzipSync(DATOS)));
  assert.equal(r, 'descargado');
  assert.deepEqual(readFileSync(join(dir, 'lib.dll')), DATOS);
});

test('un hash distinto falla y no escribe nada ni deja temporales', async () => {
  const dir = carpeta();
  const otro = gzipSync(Buffer.from('contenido alterado'));
  await assert.rejects(
    descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, respuesta(otro)),
    /SHA-256/,
  );
  assert.deepEqual(readdirSync(dir), []);
});

test('un hash distinto no pisa el archivo que ya había', async () => {
  const dir = carpeta();
  writeFileSync(join(dir, 'lib.dll'), 'versión vieja');
  await assert.rejects(
    descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, respuesta(gzipSync(Buffer.from('alterado')))),
    /SHA-256/,
  );
  assert.equal(readFileSync(join(dir, 'lib.dll'), 'utf8'), 'versión vieja');
});

test('una respuesta de error del servidor falla con el estado', async () => {
  const dir = carpeta();
  await assert.rejects(
    descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, respuesta(new Uint8Array(), 404)),
    /404/,
  );
  assert.deepEqual(readdirSync(dir), []);
});

test('algo que no es gzip falla con un mensaje claro', async () => {
  const dir = carpeta();
  await assert.rejects(
    descargar({ nombre: 'lib.dll', sha256: HASH, url: DIRECCION }, dir, respuesta(Buffer.from('esto no es gzip'))),
    /gzip/,
  );
  assert.deepEqual(readdirSync(dir), []);
});

const DLL = { nombre: 'lib.dll', sha256: HASH, url: DIRECCION };
const SO = { nombre: 'lib.so', sha256: HASH, url: DIRECCION };
const MANIFIESTO: Manifiesto = { windows: { archivos: [DLL] }, linux: { archivos: [SO] } };

test('cada sistema tiene sus archivos', () => {
  assert.deepEqual(archivosDe(MANIFIESTO, 'windows'), [DLL]);
  assert.deepEqual(archivosDe(MANIFIESTO, 'linux'), [SO]);
});

test('un sistema sin biblioteca fijada falla y lo dice', () => {
  assert.throws(() => archivosDe({ windows: { archivos: [DLL] } }, 'linux'), /no fija ninguna libmpv para linux/);
  assert.throws(() => archivosDe({ linux: { archivos: [] } }, 'linux'), /no fija ninguna libmpv para linux/);
});

test('sin opciones, usa el sistema en marcha y la carpeta por defecto', () => {
  assert.deepEqual(leerOpciones([], 'win32'), { sistema: 'windows', carpeta: undefined });
  assert.deepEqual(leerOpciones([], 'linux'), { sistema: 'linux', carpeta: undefined });
});

test('se puede pedir otro sistema y otra carpeta, en cualquier orden', () => {
  assert.deepEqual(leerOpciones(['--sistema=linux', 'x/lib'], 'win32'), { sistema: 'linux', carpeta: 'x/lib' });
  assert.deepEqual(leerOpciones(['x/lib', '--sistema=windows'], 'linux'), { sistema: 'windows', carpeta: 'x/lib' });
});

test('un sistema sin soporte, una opción desconocida o dos carpetas fallan', () => {
  assert.throws(() => leerOpciones([], 'darwin'), /darwin/);
  assert.throws(() => leerOpciones(['--sistema=mac'], 'linux'), /mac/);
  assert.throws(() => leerOpciones(['--sistem=linux'], 'linux'), /--sistem=linux/);
  assert.throws(() => leerOpciones(['a', 'b'], 'linux'), /una sola carpeta/);
});

test('el manifiesto del repo fija la biblioteca de cada sistema con un SHA-256 completo', () => {
  const real = JSON.parse(readFileSync(new URL('../deps/libmpv.json', import.meta.url), 'utf8')) as Manifiesto;
  for (const [sistema, nombre] of [['windows', 'libmpv-2.dll'], ['linux', 'libmpv.so.2']] as const) {
    const [archivo] = archivosDe(real, sistema);
    assert.equal(archivo?.nombre, nombre);
    assert.match(archivo?.sha256 ?? '', /^[0-9a-f]{64}$/);
  }
});
