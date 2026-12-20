import assert from 'node:assert/strict';
import { test } from 'node:test';
import { aObraAResolver, resolverObra, type DepsResolver, type FichaResumida, type ObraAResolver } from './resolverObra.ts';

// Series reales de animeav1; los malId de Stone Ocean son de ejemplo (la regla solo mira si coinciden).
const STONE_OCEAN = { aid: 2901, slug: 'jojo-no-kimyou-na-bouken-part-6-stone-ocean', title: 'JoJo no Kimyou na Bouken Part 6: Stone Ocean' };
const BEYBLADE_2001 = { aid: 10, slug: 'bakuten-shoot-beyblade', title: 'Bakuten Shoot Beyblade' };
const FRIEREN = { aid: 20, slug: 'sousou-no-frieren', title: 'Sousou no Frieren' };

const obra = (extra: Partial<ObraAResolver> = {}): ObraAResolver => ({
  anilistId: 1, malId: null, tituloRomaji: 'Sousou no Frieren', tituloIngles: null, sinonimos: [], relaciones: [], ...extra,
});

function deps(busqueda: Record<string, typeof FRIEREN[]>, fichas: Record<string, FichaResumida>, extra: Partial<DepsResolver> = {}) {
  const buscadas: string[] = [];
  const leidas: string[] = [];
  const d: DepsResolver = {
    buscar: async (t) => (buscadas.push(t), busqueda[t] ?? []),
    ficha: async (s) => {
      leidas.push(s);
      const f = fichas[s];
      if (!f) throw new Error(`ficha inesperada: ${s}`);
      return f;
    },
    ...extra,
  };
  return { d, buscadas, leidas };
}

test('título exacto: se acepta sin leer fichas', async () => {
  const { d, leidas } = deps({ 'Sousou no Frieren': [FRIEREN] }, {});
  assert.deepEqual(await resolverObra(obra({ malId: 52991 }), d), { tipo: 'serie', aid: 20, slug: FRIEREN.slug, titulo: FRIEREN.title, por: 'titulo' });
  assert.deepEqual(leidas, []);
});

test('los candidatos previos se miran antes que la búsqueda: con uno exacto no se busca', async () => {
  const { d, buscadas } = deps({}, {}, { candidatosPrevios: [FRIEREN] });
  assert.equal((await resolverObra(obra(), d)).tipo, 'serie');
  assert.deepEqual(buscadas, []);
});

// confianza('Sousou no Frieren', 'Frieren') medida = 0,7: ≥ 0,6 y < 0,99, así que llega a la rama del malId.
test('título dudoso confirmado por malId', async () => {
  const { d, leidas } = deps({ 'Frieren': [FRIEREN] }, { [FRIEREN.slug]: { malId: 52991, episodios: 28 } });
  const r = await resolverObra(obra({ tituloRomaji: 'Frieren', malId: 52991 }), d);
  assert.deepEqual(r, { tipo: 'serie', aid: 20, slug: FRIEREN.slug, titulo: FRIEREN.title, por: 'mal' });
  assert.deepEqual(leidas, [FRIEREN.slug]);
});

// confianza('Bakuten Shoot Beyblade', obra con sinónimo 'Bakuten Shoot Beyblade X') medida = 0,955: pasa el umbral, así que
// el único freno es el malId de la ficha (288 ≠ 56566), que se tiene que leer.
test('BEYBLADE X: el título pasa 0,85 pero el malId de la ficha es otro → no está', async () => {
  const { d, leidas } = deps({ 'BEYBLADE X': [BEYBLADE_2001] }, { [BEYBLADE_2001.slug]: { malId: 288, episodios: 51 } });
  const r = await resolverObra(obra({ tituloRomaji: 'BEYBLADE X', sinonimos: ['Bakuten Shoot Beyblade X'], malId: 56566 }), d);
  assert.deepEqual(r, { tipo: 'no_esta' });
  assert.deepEqual(leidas, [BEYBLADE_2001.slug]);
});

test('Stone Ocean Part 2: animeav1 junta las partes; el malId es el de la PREQUEL y tiene más episodios', async () => {
  const titulo = 'JoJo no Kimyou na Bouken: Stone Ocean Part 2';
  const { d } = deps({ [titulo]: [STONE_OCEAN] }, { [STONE_OCEAN.slug]: { malId: 48661, episodios: 38 } });
  const r = await resolverObra(obra({ tituloRomaji: titulo, malId: 51367, relaciones: [{ tipo: 'PREQUEL', malId: 48661, episodios: 12 }] }), d);
  assert.deepEqual(r, { tipo: 'serie', aid: 2901, slug: STONE_OCEAN.slug, titulo: STONE_OCEAN.title, por: 'relacion' });
});

// confianza('Sousou no Frieren', 'Sousou no Frieren 2nd Season') medida = 0,641 (con la penalización de temporada): ≥ 0,6 y < 0,85,
// así que solo la regla de episodios puede aceptarla, y no debe (12 no es > 12).
test('una 2.ª temporada que animeav1 no tiene no cae en la 1.ª (mismos episodios que la relación)', async () => {
  const titulo = 'Sousou no Frieren 2nd Season';
  const { d, leidas } = deps({ [titulo]: [FRIEREN] }, { [FRIEREN.slug]: { malId: 100, episodios: 12 } });
  const r = await resolverObra(obra({ tituloRomaji: titulo, malId: 200, relaciones: [{ tipo: 'PREQUEL', malId: 100, episodios: 12 }] }), d);
  assert.deepEqual(r, { tipo: 'no_esta' });
  assert.deepEqual(leidas, [FRIEREN.slug]);
});

test('PARENT no cuenta como «la otra parte» (minis y spin-offs)', async () => {
  const principal = { aid: 40, slug: 'hotaru-no-yomeiri', title: 'Hotaru no Yomeiri' };
  const { d, leidas } = deps({ 'Hotaru no Yomeiri: Choitashi': [principal] }, { [principal.slug]: { malId: 63293, episodios: 30 } });
  const r = await resolverObra(obra({ tituloRomaji: 'Hotaru no Yomeiri: Choitashi', malId: 65184, relaciones: [{ tipo: 'PARENT', malId: 63293, episodios: 12 }] }), d);
  assert.deepEqual(r, { tipo: 'no_esta' });
  assert.deepEqual(leidas, [principal.slug]); // 0,762 de título: se lee la ficha y PARENT no la acepta
});

// confianza('Sousou no Frieren', 'Sousou no Frieren Hen') medida = 0,889: entre UMBRAL_AUTO (0,85) y EXACTO (0,99),
// así que no es título exacto y la decisión la toma la regla del umbral. Con 'Frieren' vs 'Sousou no Frieren' = 0,7 (≥ 0,6, < 0,85).
const CASI = { ...FRIEREN, title: 'Sousou no Frieren Hen' };

test('sin malId en la obra: vale el umbral de 0,85 por título, como antes (sin leer fichas)', async () => {
  const { d, leidas } = deps({ 'Sousou no Frieren': [CASI] }, {});
  const r = await resolverObra(obra(), d);
  assert.deepEqual(r, { tipo: 'serie', aid: 20, slug: FRIEREN.slug, titulo: CASI.title, por: 'titulo' });
  assert.deepEqual(leidas, []);
});

test('si ninguna ficha trae malId, decide el umbral de título (tras leer la ficha)', async () => {
  const { d, leidas } = deps({ 'Sousou no Frieren': [CASI] }, { [FRIEREN.slug]: { malId: null, episodios: 28 } });
  const r = await resolverObra(obra({ malId: 52991 }), d);
  assert.deepEqual(r, { tipo: 'serie', aid: 20, slug: FRIEREN.slug, titulo: CASI.title, por: 'titulo' });
  assert.deepEqual(leidas, [FRIEREN.slug]);
});

test('sin resultados: no está; un fallo de red se propaga (no es «no está»)', async () => {
  const { d } = deps({}, {});
  assert.deepEqual(await resolverObra(obra({ tituloRomaji: 'Nada' }), d), { tipo: 'no_esta' });
  await assert.rejects(resolverObra(obra(), { ...d, buscar: async () => Promise.reject(new Error('SinRed')) }));
});

test('aObraAResolver toma lo necesario y rellena malId/episodios de relaciones antiguas con null', () => {
  const o = aObraAResolver({
    anilistId: 5, malId: 9, tituloRomaji: 'R', tituloIngles: 'E', sinonimos: ['S'],
    relaciones: [{ anilistId: 6, tipo: 'SEQUEL', titulo: 'X', portada: null }],
  });
  assert.deepEqual(o, { anilistId: 5, malId: 9, tituloRomaji: 'R', tituloIngles: 'E', sinonimos: ['S'], relaciones: [{ tipo: 'SEQUEL', malId: null, episodios: null }] });
});
