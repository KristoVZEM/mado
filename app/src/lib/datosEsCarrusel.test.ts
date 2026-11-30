import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { Ficha } from '../../../core/src/index.ts';
import { datosEsCarrusel, type DepsDatosEs } from './datosEsCarrusel.ts';

const ficha = (synopsis: string, genres: string[]): Ficha => ({
  title: 'Serie',
  episodes: [{ id: 1, number: 1 }],
  synopsis,
  genres,
  status: '',
  anio: null, malId: null,
});

function deps(over: Partial<DepsDatosEs> = {}) {
  const guardadas: Array<{ slug: string; datos: string }> = [];
  const pedidas: string[] = [];
  const d: DepsDatosEs = {
    leerCache: async () => null,
    guardarCache: async (slug, datos) => void guardadas.push({ slug, datos }),
    pedir: async (slug) => (pedidas.push(slug), ficha('De la fuente.', ['Acción'])),
    ...over,
  };
  return { d, guardadas, pedidas };
}

test('con la serie en la caché la devuelve sin pedir nada a la fuente', async () => {
  const { d, pedidas, guardadas } = deps({
    leerCache: async () => JSON.stringify(ficha('Guardada.', ['Drama', 'Misterio'])),
  });
  assert.deepEqual(await datosEsCarrusel(d, 'death-note'), { sinopsis: 'Guardada.', generos: ['Drama', 'Misterio'] });
  assert.deepEqual(pedidas, []);
  assert.deepEqual(guardadas, []);
});

test('sinopsis vacía en la caché es null (vale la de AniList) y no se vuelve a pedir', async () => {
  const { d, pedidas } = deps({ leerCache: async () => JSON.stringify(ficha('', [])) });
  assert.deepEqual(await datosEsCarrusel(d, 'x'), { sinopsis: null, generos: [] });
  assert.deepEqual(pedidas, []);
});

test('sin caché la pide a la fuente y la guarda para la Ficha', async () => {
  const { d, pedidas, guardadas } = deps();
  assert.deepEqual(await datosEsCarrusel(d, 'death-note'), { sinopsis: 'De la fuente.', generos: ['Acción'] });
  assert.deepEqual(pedidas, ['death-note']);
  assert.equal(guardadas.length, 1);
  assert.equal(guardadas[0].slug, 'death-note');
  assert.equal(JSON.parse(guardadas[0].datos).synopsis, 'De la fuente.');
});

test('una caché rota cuenta como si no hubiera', async () => {
  const { d, pedidas } = deps({ leerCache: async () => '{"roto":' });
  assert.deepEqual(await datosEsCarrusel(d, 'x'), { sinopsis: 'De la fuente.', generos: ['Acción'] });
  assert.deepEqual(pedidas, ['x']);
});

test('si leer la caché falla, pide a la fuente', async () => {
  const { d, pedidas } = deps({
    leerCache: async () => {
      throw new Error('sin base');
    },
  });
  assert.deepEqual(await datosEsCarrusel(d, 'x'), { sinopsis: 'De la fuente.', generos: ['Acción'] });
  assert.deepEqual(pedidas, ['x']);
});

test('si la fuente falla, devuelve «fallo»', async () => {
  const { d, guardadas } = deps({
    pedir: async () => {
      throw new Error('sin red');
    },
  });
  assert.equal(await datosEsCarrusel(d, 'x'), 'fallo');
  assert.deepEqual(guardadas, []);
});

test('si guardar en la caché falla, los datos se devuelven igual', async () => {
  const { d } = deps({
    guardarCache: async () => {
      throw new Error('disco lleno');
    },
  });
  assert.deepEqual(await datosEsCarrusel(d, 'x'), { sinopsis: 'De la fuente.', generos: ['Acción'] });
});
