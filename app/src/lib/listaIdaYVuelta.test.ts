import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { EntradaLista, LocalSync } from '../../../core/src/index.ts';
import type { Importacion } from './datos.ts';
import { bajadaInicial } from './importarLista.ts';
import { crearSincronizador } from './sincronizacion.ts';

// Una lista de AniList inventada. Que la base guarde cada importación y la devuelva como `local` lo comprueba
// `importacion.rs` con este mismo archivo.
const { lista, series } = JSON.parse(readFileSync(new URL('../pruebas/lista-anilist.json', import.meta.url), 'utf8')) as {
  lista: EntradaLista[];
  series: { importacion: Importacion; local: LocalSync }[];
};

test('de cada serie se trae lo que dice AniList', () => {
  const porId = new Map(lista.map((e) => [e.anilistId, e]));
  for (const { importacion: i } of series) assert.deepEqual(bajadaInicial(i.aid, i.medias, i.partes, porId), i.bajada);
});

test('después de traer la lista, sincronizar no sube ni baja nada', async () => {
  const escrituras: unknown[] = [];
  const s = crearSincronizador({
    cuenta: async () => ({ usuarioId: 1, nombre: 'ana', ultimaSync: 1 }),
    locales: async () => series.map((x) => x.local),
    remotos: async () => lista,
    remotoDe: async () => null,
    subir: async (c) => (escrituras.push(...c), { ok: c.length, fallos: [] }),
    bajar: async (b) => (escrituras.push(...b), b.length),
    marcarSincronizada: async () => {},
    alDesautorizar: async () => {},
    ahora: () => 0,
  });
  for (let vez = 0; vez < 2; vez++) {
    assert.deepEqual(await s.sincronizar(), { subidas: 0, bajadas: 0, conflictos: 0, fallos: 0 });
  }
  assert.deepEqual(escrituras, []);
});
