import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { MediaAnilist, Parte } from '../../../core/src/index.ts';
import { cadenaDeSecuelas, revisarPartes } from './partes.ts';

const media = (anilistId: number, episodios: number | null, secuelas: number[] = [], o: Partial<MediaAnilist> = {}): MediaAnilist => ({
  anilistId, malId: anilistId * 10, tituloRomaji: `Obra ${anilistId}`, tituloIngles: null, tituloNativo: null, sinopsis: null,
  generos: [], formato: 'TV', estudio: null, puntuacion: null, episodios, estado: 'FINISHED', portada: null, banner: null,
  siguienteEp: null, siguienteEn: null, sinonimos: [], anio: 2020 + anilistId, duracion: null,
  relaciones: secuelas.map((id) => ({ anilistId: id, tipo: 'SEQUEL', titulo: '', portada: null })), ...o,
});
const ficha = (n: number, malId = 10) => ({ malId, episodes: Array.from({ length: n }, (_, i) => ({ id: i, number: i + 1 })) });

function entorno(obras: MediaAnilist[]) {
  const pedidas: number[] = [];
  const guardadas: Parte[][] = [];
  const medias: number[] = [];
  return {
    pedidas, guardadas, medias,
    deps: {
      obra: async (id: number) => (pedidas.push(id), obras.find((o) => o.anilistId === id) ?? null),
      guardarMedia: async (m: MediaAnilist) => void medias.push(m.anilistId),
      guardarPartes: async (_aid: number, _primera: number, p: Parte[]) => (guardadas.push(p), true),
    },
  };
}

test('reparte y guarda las obras antes que el reparto', async () => {
  const { deps, guardadas, medias } = entorno([media(2, 13)]);
  assert.equal(await revisarPartes(7, media(1, 12, [2]), ficha(25), deps), true);
  assert.deepEqual(guardadas, [[{ anilistId: 1, desde: 1, hasta: 12 }, { anilistId: 2, desde: 13, hasta: 25 }]]);
  assert.deepEqual(medias, [2]);
});

test('sin episodios de más no pregunta a AniList y quita un reparto anterior', async () => {
  const { deps, pedidas, guardadas } = entorno([]);
  await revisarPartes(7, media(1, 12, [2]), ficha(12), deps);
  assert.deepEqual([pedidas, guardadas], [[], [[]]]);
});

test('si no se puede decidir deja lo que hubiera', async () => {
  const { deps, guardadas } = entorno([media(2, null, [], { estado: 'RELEASING' })]);
  assert.equal(await revisarPartes(7, media(1, 12, [2]), ficha(16), deps), false);
  assert.deepEqual(guardadas, []);
});

test('si AniList falla, lanza y no guarda nada', async () => {
  const { deps, guardadas } = entorno([]);
  deps.obra = async () => { throw new Error('sin red'); };
  await assert.rejects(revisarPartes(7, media(1, 12, [2]), ficha(25), deps));
  assert.deepEqual(guardadas, []);
});

test('la cadena se salta películas y OVA, y elige la secuela más antigua', async () => {
  const { deps } = entorno([media(2, 1, [], { formato: 'MOVIE' }), media(3, 13), media(4, 13, [], { anio: 2030 })]);
  const c = await cadenaDeSecuelas(media(1, 12, [2, 4, 3]), 25, deps.obra);
  assert.deepEqual(c.map((m) => m.anilistId), [1, 3]);
});

test('la cadena para al llegar al total y no se queda en un bucle', async () => {
  const { deps, pedidas } = entorno([media(1, 12, [2]), media(2, 12, [1]), media(3, 12)]);
  assert.equal((await cadenaDeSecuelas(media(1, 12, [2]), 24, deps.obra)).length, 2);
  assert.deepEqual(pedidas, [2]);
  assert.equal((await cadenaDeSecuelas(media(1, 12, [2]), 99, deps.obra)).length, 2);
});
