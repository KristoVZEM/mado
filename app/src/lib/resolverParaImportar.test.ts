import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { MediaAnilist, ResultadoBusqueda } from '../../../core/src/index.ts';
import { resolverParaImportar, type DepsResolverImportar, type FichaImportar } from './resolverParaImportar.ts';

const media = (anilistId: number, titulo: string, o: Partial<MediaAnilist> = {}): MediaAnilist => ({
  anilistId, malId: anilistId * 10, tituloRomaji: titulo, tituloIngles: null, tituloNativo: null, sinopsis: null,
  generos: [], formato: 'TV', estudio: null, puntuacion: null, episodios: 12, estado: 'FINISHED', portada: null, banner: null,
  siguienteEp: null, siguienteEn: null, sinonimos: [], anio: 2020, duracion: null, relaciones: [], ...o,
});
const rel = (tipo: string, m: number, malId: number) => ({ anilistId: m, tipo, titulo: '', portada: null, malId, episodios: 12 });
const ficha = (malId: number | null, n = 12): FichaImportar => ({
  malId, anio: 2020, episodes: Array.from({ length: n }, (_, i) => ({ id: i, number: i + 1 })),
});
const FRIEREN = { aid: 20, slug: 'sousou-no-frieren', title: 'Sousou no Frieren' } as ResultadoBusqueda;
const SPY = { aid: 7, slug: 'spy-x-family', title: 'Spy x Family' } as ResultadoBusqueda;

function deps(resultados: ResultadoBusqueda[], fichas: Record<string, FichaImportar>, obras: MediaAnilist[] = []) {
  const leidas: string[] = [];
  const d: DepsResolverImportar = {
    buscar: async () => resultados,
    ficha: async (s) => {
      leidas.push(s);
      const f = fichas[s];
      if (!f) throw new Error(`ficha inesperada: ${s}`);
      return f;
    },
    obrasDeMal: async (malId) => obras.filter((o) => o.malId === malId),
    obra: async (id) => obras.find((o) => o.anilistId === id) ?? null,
  };
  return { d, leidas };
}

test('mismo malId: se añade con confianza 1, aunque el título solo se parezca', async () => {
  const o = media(1, 'Frieren');
  const { d } = deps([FRIEREN], { [FRIEREN.slug]: ficha(10) }, [o]);
  assert.deepEqual(await resolverParaImportar(o, d), {
    tipo: 'serie', serie: { aid: 20, slug: FRIEREN.slug, titulo: FRIEREN.title }, medias: [o], partes: [], confianza: 1,
  });
});

test('un título exacto no basta: la ficha se lee y, con otro malId, no se añade', async () => {
  const { d, leidas } = deps([FRIEREN], { [FRIEREN.slug]: ficha(999) });
  assert.deepEqual(await resolverParaImportar(media(1, 'Sousou no Frieren'), d), { tipo: 'no', motivo: 'sin_confirmar' });
  assert.deepEqual(leidas, [FRIEREN.slug]);
});

test('sin malId en la ficha o en la obra, solo vale el título exacto', async () => {
  const sinFicha = deps([FRIEREN], { [FRIEREN.slug]: ficha(null) }).d;
  assert.equal((await resolverParaImportar(media(1, 'Sousou no Frieren'), sinFicha)).tipo, 'serie');
  assert.deepEqual(await resolverParaImportar(media(1, 'Frieren'), sinFicha), { tipo: 'no', motivo: 'sin_confirmar' });
  const conFicha = deps([FRIEREN], { [FRIEREN.slug]: ficha(5) }).d;
  assert.equal((await resolverParaImportar(media(1, 'Sousou no Frieren', { malId: null }), conFicha)).tipo, 'serie');
});

test('sin ningún título parecido: no está, y no se lee ninguna ficha', async () => {
  const { d, leidas } = deps([SPY], {});
  assert.deepEqual(await resolverParaImportar(media(1, 'Mushishi'), d), { tipo: 'no', motivo: 'no_esta' });
  assert.deepEqual(leidas, []);
});

const P1 = media(1, 'Spy x Family', { relaciones: [rel('SEQUEL', 2, 20)] });
const P2 = media(2, 'Spy x Family Part 2', { episodios: 13, anio: 2022, sinonimos: ['Spy x Family'], relaciones: [rel('PREQUEL', 1, 10), rel('SEQUEL', 3, 30)] });
const P3 = media(3, 'Spy x Family Part 3', { anio: 2023, sinonimos: ['Spy x Family'], relaciones: [rel('PREQUEL', 2, 20)] });

test('la página junta las partes: cualquiera de ellas trae la serie entera', async () => {
  const dos = deps([SPY], { [SPY.slug]: ficha(10, 25) }, [P1, P2]).d;
  const esperadas = [{ anilistId: 1, desde: 1, hasta: 12 }, { anilistId: 2, desde: 13, hasta: 25 }];
  for (const o of [P1, P2]) {
    const r = await resolverParaImportar(o, dos);
    assert.equal(r.tipo, 'serie');
    if (r.tipo !== 'serie') return;
    assert.deepEqual(r.partes, esperadas);
    assert.deepEqual(r.medias.map((m) => m.anilistId), [1, 2]);
    assert.equal(r.confianza, 1);
  }
  const tres = deps([SPY], { [SPY.slug]: ficha(10, 37) }, [P1, P2, P3]).d;
  const r = await resolverParaImportar(P3, tres);
  assert.deepEqual(r.tipo === 'serie' && r.partes.length, 3, 'la tercera no tiene relación directa con la primera');
});

test('la página es de la precuela y los episodios no cuadran: otra parte', async () => {
  const { d } = deps([SPY], { [SPY.slug]: ficha(10, 12) }, [P1, P2]);
  assert.deepEqual(await resolverParaImportar(P2, d), { tipo: 'no', motivo: 'otra_parte' });
});

test('varias obras con el mismo malId: decide elegirPorMal y la otra no se añade', async () => {
  const a = media(1, 'Spy x Family', { malId: 50, episodios: 12 });
  const b = media(2, 'Spy x Family Recap', { malId: 50, episodios: 1, anio: 2023 });
  const { d } = deps([SPY], { [SPY.slug]: ficha(50, 12) }, [a, b]);
  assert.equal((await resolverParaImportar(a, d)).tipo, 'serie');
  assert.deepEqual(await resolverParaImportar({ ...b, sinonimos: ['Spy x Family'] }, d), { tipo: 'no', motivo: 'otra_parte' });
});

test('sigue con el siguiente candidato si el primero es otra parte', async () => {
  const pagina2 = { aid: 8, slug: 'spy-x-family-part-2', title: 'Spy x Family Part 2' } as ResultadoBusqueda;
  const o = media(2, 'Spy x Family', { malId: 20, relaciones: [rel('PREQUEL', 1, 10)], sinonimos: ['Spy x Family Part 2'] });
  const { d } = deps([SPY, pagina2], { [SPY.slug]: ficha(10), [pagina2.slug]: ficha(20) }, [P1, o]);
  const r = await resolverParaImportar(o, d);
  assert.equal(r.tipo === 'serie' && r.serie.aid, 8);
});

test('un fallo de red se propaga: no significa que no esté', async () => {
  const { d } = deps([FRIEREN], {});
  await assert.rejects(resolverParaImportar(media(1, 'Sousou no Frieren'), d), /ficha inesperada/);
});
