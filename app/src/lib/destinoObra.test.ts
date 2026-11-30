import assert from 'node:assert/strict';
import { test } from 'node:test';
import { destinoDeObra } from './destinoObra.ts';

// Resultados reales de animeav1 (2026-11-30).
const SBR = { aid: 3833, slug: 'steel-ball-run-jojo-no-kimyou-na-bouken', title: 'Steel Ball Run: JoJo no Kimyou na Bouken' };
const STONE_OCEAN = { aid: 2901, slug: 'jojo-no-kimyou-na-bouken-part-6-stone-ocean', title: 'JoJo no Kimyou na Bouken Part 6: Stone Ocean' };
const ARPEGGIO = { aid: 689, slug: 'aoki-hagane-no-arpeggio-ars-nova', title: 'Aoki Hagane no Arpeggio: Ars Nova' };

const obra = (anilistId: number, titulo: string) => ({ anilistId, titulo });

test('con una coincidencia firme que no es la serie abierta, abre su Ficha', () => {
  const d = destinoDeObra([ARPEGGIO, SBR], obra(210482, 'JoJo no Kimyou na Bouken: Steel Ball Run - 2nd & 3rd STAGE'), 'otra-serie');
  assert.deepEqual(d, { tipo: 'ficha', res: SBR });
});

test('si la mejor coincidencia es la serie abierta, es «misma» (Steel Ball Run: AniList la parte, animeav1 no)', () => {
  const d = destinoDeObra([SBR, ARPEGGIO], obra(190327, 'JoJo no Kimyou na Bouken: Steel Ball Run - 1st STAGE'), SBR.slug);
  assert.deepEqual(d, { tipo: 'misma' });
});

test('sin coincidencia firme va al Catálogo, aunque haya resultados', () => {
  assert.deepEqual(destinoDeObra([STONE_OCEAN], obra(146722, 'JoJo no Kimyou na Bouken: Stone Ocean Part 2'), SBR.slug), { tipo: 'catalogo' });
  assert.deepEqual(destinoDeObra([], obra(1, 'Lo que sea'), SBR.slug), { tipo: 'catalogo' });
});

test('elige el mejor resultado, no el primero que pasa el umbral', () => {
  const temporada2 = { aid: 2, slug: 'serie-2nd-season', title: 'Serie 2nd Season' };
  const temporada1 = { aid: 1, slug: 'serie', title: 'Serie' };
  assert.deepEqual(destinoDeObra([temporada1, temporada2], obra(9, 'Serie 2nd Season'), 'nada'), { tipo: 'ficha', res: temporada2 });
});
