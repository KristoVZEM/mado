import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { FilaDescarga } from './descargas.ts';
import { agrupar, porcentaje, textoMotivo, textoTamano, textoVelocidad } from './descargasVista.ts';

const fila = (extra: Partial<FilaDescarga>): FilaDescarga => ({
  aid: 1, numero: 1, idioma: 'SUB', slug: 's', titulo: 'Serie', raiz: 'C:\\r', carpeta: 'Serie', archivo: 'Serie - 01.mp4',
  estado: 'completa', motivo: null, orden: 1, servidor: null, hechos: 0, total: null, bytes: 0, creadaEn: 0,
  completadaEn: null, falta: false, ...extra,
});

test('agrupar separa activa, problemas y cola por orden', () => {
  const v = agrupar([
    fila({ numero: 5, estado: 'pendiente', orden: 9 }),
    fila({ numero: 4, estado: 'pausada', orden: 3 }),
    fila({ numero: 3, estado: 'descargando', orden: 2 }),
    fila({ numero: 2, estado: 'error', motivo: 'sin_red', orden: 5 }),
  ]);
  assert.equal(v.activa?.numero, 3);
  assert.deepEqual(v.problemas.map((f) => f.numero), [2]);
  assert.deepEqual(v.enCola.map((f) => f.numero), [4, 5]);
  assert.deepEqual(v.descargadas, []);
});

test('la activa del evento manda aunque la tabla aún diga pendiente', () => {
  const v = agrupar(
    [fila({ numero: 11, estado: 'pendiente', orden: 1 }), fila({ numero: 12, estado: 'pendiente', orden: 2 })],
    { aid: 1, numero: 11 },
  );
  assert.equal(v.activa?.numero, 11);
  assert.deepEqual(v.enCola.map((f) => f.numero), [12]);
});

test('las descargadas van por serie, con bytes, faltan y raíz sin respuesta', () => {
  const v = agrupar([
    fila({ aid: 1, numero: 2, bytes: 100, completadaEn: 10, falta: true }),
    fila({ aid: 1, numero: 1, bytes: 50, completadaEn: 5 }),
    fila({ aid: 2, titulo: 'Otra', numero: 1, bytes: 7, completadaEn: 20, falta: null }),
  ]);
  assert.deepEqual(v.descargadas.map((g) => g.aid), [2, 1], 'la última terminada, primero');
  const [otra, serie] = v.descargadas;
  assert.deepEqual(serie!.episodios.map((f) => f.numero), [1, 2]);
  assert.equal(serie!.bytes, 150);
  assert.equal(serie!.faltan, 1);
  assert.equal(serie!.raizInaccesible, false);
  assert.equal(otra!.raizInaccesible, true);
});

test('textoTamano en MB enteros y GB con un decimal', () => {
  assert.equal(textoTamano(97 * 1024 * 1024), '97 MB');
  assert.equal(textoTamano(1.4 * 1024 ** 3), '1,4 GB');
  assert.equal(textoTamano(1000), '1 MB');
  assert.equal(textoTamano(0), '0 MB');
});

test('textoVelocidad y porcentaje', () => {
  assert.equal(textoVelocidad(1.8 * 1024 * 1024), '1,8 MB/s');
  assert.equal(textoVelocidad(850 * 1024), '850 KB/s');
  assert.equal(porcentaje({ hechos: 68, total: 100 }), 68);
  assert.equal(porcentaje({ hechos: 2, total: 3 }), 66);
  assert.equal(porcentaje({ hechos: 5, total: null }), null);
});

test('cada motivo tiene texto corto y detalle', () => {
  assert.deepEqual(textoMotivo('sin_red'), { corto: 'Sin red', detalle: 'Sin conexión. Sigue sola cuando vuelva.' });
  for (const m of ['bloqueo', 'fuente_cambio', 'servidor', 'disco', 'sin_carpeta', 'sin_servidor'] as const) {
    assert.ok(textoMotivo(m).corto && textoMotivo(m).detalle, m);
  }
});
