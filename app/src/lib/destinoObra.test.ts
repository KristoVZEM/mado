import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { MediaAnilist } from '../../../core/src/index.ts';
import type { FilaFuenteObra, SerieFuente } from './datos.ts';
import { destinoDeObra, type DepsDestino } from './destinoObra.ts';
import type { DepsResolver } from './resolverObra.ts';

const AHORA = 1_000_000_000;
const SBR: SerieFuente = { aid: 3833, slug: 'steel-ball-run-jojo-no-kimyou-na-bouken', titulo: 'Steel Ball Run: JoJo no Kimyou na Bouken' };
const SIETE = { aid: 7, slug: 'violet-evergarden', title: 'Violet Evergarden' };

const media = (extra: Partial<MediaAnilist>): MediaAnilist => ({
  anilistId: 1, malId: null, tituloRomaji: 'X', tituloIngles: null, tituloNativo: null, sinopsis: null, generos: [], formato: null,
  estudio: null, puntuacion: null, episodios: null, estado: null, portada: null, banner: null, siguienteEp: null, siguienteEn: null,
  relaciones: [], sinonimos: [], anio: null, duracion: null, ...extra,
});

function deps(extra: Partial<DepsDestino> = {}, resolver: Partial<DepsResolver> = {}) {
  const guardadas: [number, SerieFuente | null][] = [];
  const d: DepsDestino = {
    leerGuardada: async () => null,
    guardar: async (id, s) => void guardadas.push([id, s]),
    obra: async () => null,
    resolver: { buscar: async () => [], ficha: async () => ({ malId: null, episodios: 0 }), ...resolver },
    ahoraMs: AHORA,
    ...extra,
  };
  return { d, guardadas };
}

test('lo ya comprobado y vigente abre directo, sin red', async () => {
  const fila: FilaFuenteObra = { anilistId: 7, serie: { aid: 7, slug: SIETE.slug, titulo: SIETE.title }, comprobadoEn: AHORA - 1000 };
  const { d } = deps({ leerGuardada: async () => fila, obra: async () => assert.fail('no debe pedir a AniList') });
  assert.deepEqual(await destinoDeObra({ anilistId: 7, titulo: 'Violet' }, { aid: 1, malId: null }, d), { tipo: 'ficha', serie: fila.serie });
});

test('mismo malId que la serie abierta: es «misma», sin buscar (Steel Ball Run)', async () => {
  const { d } = deps({ obra: async () => media({ anilistId: 190327, malId: 61469 }) }, { buscar: async () => assert.fail('no debe buscar') });
  assert.deepEqual(await destinoDeObra({ anilistId: 190327, titulo: '1st STAGE' }, { aid: SBR.aid, malId: 61469 }, d), { tipo: 'misma' });
});

test('resuelta a la serie abierta: «misma»; a otra: abre su Ficha y lo recuerda', async () => {
  const { d, guardadas } = deps({ obra: async () => media({ anilistId: 7, tituloRomaji: "Violet Evergarden" }) }, { buscar: async () => [SIETE] });
  const r = await destinoDeObra({ anilistId: 7, titulo: 'Violet Evergarden' }, { aid: 1, malId: null }, d);
  assert.deepEqual(r, { tipo: 'ficha', serie: { aid: 7, slug: SIETE.slug, titulo: SIETE.title } });
  assert.deepEqual(guardadas, [[7, { aid: 7, slug: SIETE.slug, titulo: SIETE.title }]]);
  assert.deepEqual(await destinoDeObra({ anilistId: 7, titulo: 'Violet Evergarden' }, { aid: 7, malId: null }, d), { tipo: 'misma' });
});

test('si AniList falla, se resuelve solo por título', async () => {
  const { d, guardadas } = deps({ obra: async () => Promise.reject(new Error('sin red')) }, { buscar: async () => [SIETE] });
  assert.equal((await destinoDeObra({ anilistId: 7, titulo: 'Violet Evergarden' }, { aid: 1, malId: null }, d)).tipo, 'ficha');
  assert.deepEqual(guardadas, [], 'un resultado degradado (sin malId) no se recuerda');
});

test('si AniList devuelve null, tampoco se recuerda lo resuelto solo por título', async () => {
  const { d, guardadas } = deps({ obra: async () => null }, { buscar: async () => [SIETE] });
  assert.equal((await destinoDeObra({ anilistId: 7, titulo: 'Violet Evergarden' }, { aid: 1, malId: null }, d)).tipo, 'ficha');
  assert.deepEqual(guardadas, []);
});

test('si la fuente falla al buscar o al pedir la ficha, rechaza y no recuerda nada', async () => {
  const a = deps({ obra: async () => media({ anilistId: 7, tituloRomaji: "Violet Evergarden" }) }, { buscar: async () => Promise.reject(new Error('fuente caída')) });
  await assert.rejects(destinoDeObra({ anilistId: 7, titulo: 'Violet' }, { aid: 1, malId: null }, a.d), /fuente caída/);
  assert.deepEqual(a.guardadas, []);
  const b = deps({ obra: async () => media({ anilistId: 7, tituloRomaji: "Violet Evergarden Gaiden", malId: 99 }) }, { buscar: async () => [SIETE], ficha: async () => Promise.reject(new Error('ficha caída')) });
  await assert.rejects(destinoDeObra({ anilistId: 7, titulo: 'Violet Evergarden' }, { aid: 1, malId: null }, b.d), /ficha caída/);
  assert.deepEqual(b.guardadas, []);
});

test('no está: Catálogo, y se recuerda como «no está»', async () => {
  const { d, guardadas } = deps({ obra: async () => media({ anilistId: 9 }) });
  assert.deepEqual(await destinoDeObra({ anilistId: 9, titulo: 'Nada' }, { aid: 1, malId: null }, d), { tipo: 'catalogo' });
  assert.deepEqual(guardadas, [[9, null]]);
});
