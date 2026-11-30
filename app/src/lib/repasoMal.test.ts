import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { MediaAnilist } from '../../../core/src/index.ts';
import { accionRepasoMal, malIdsAPreguntar, type SerieRepasoMal } from './repasoMal.ts';

const media = (id: number, romaji: string, o: Partial<MediaAnilist> = {}): MediaAnilist => ({
  anilistId: id, malId: null, tituloRomaji: romaji, tituloIngles: null, tituloNativo: null, sinopsis: null,
  generos: [], formato: 'TV', estudio: null, puntuacion: null, episodios: 12, estado: null, portada: null,
  banner: null, siguienteEp: null, siguienteEn: null, relaciones: [], sinonimos: [], anio: 2020, duracion: null, ...o,
});
const serie = (o: Partial<SerieRepasoMal> = {}): SerieRepasoMal => ({
  aid: 1, slug: 'serie', titulo: 'Serie', confianza: 0.95, media: media(10, 'Serie', { malId: 5 }), malId: 5, ...o,
});

test('sin malId no se toca', () => {
  assert.deepEqual(accionRepasoMal(serie({ malId: null }), undefined), { tipo: 'sin-cambios' });
});

test('si la obra vinculada ya tiene ese malId: confirmar (o nada si ya era 1)', () => {
  const sbr = media(210482, 'SBR 2nd & 3rd', { malId: 61469 });
  assert.deepEqual(accionRepasoMal(serie({ malId: 61469, confianza: 0.86, media: sbr }), undefined), { tipo: 'confirmar' });
  assert.deepEqual(accionRepasoMal(serie({ malId: 61469, confianza: 1, media: sbr }), undefined), { tipo: 'sin-cambios' });
});

test('Bokura no → Bokura no Hero se corrige a Bokurano', () => {
  const s = serie({ titulo: 'Bokura no', malId: 1690, confianza: 0.76, media: media(100, 'Bokura no Hero', { malId: 9999 }) });
  const a = accionRepasoMal(s, [media(1690, 'Bokurano', { malId: 1690 })]);
  assert.equal(a.tipo === 'corregir' && a.despues.anilistId, 1690);
});

test('Slime 4th Season → Part 3 se corrige a Part 1 & 2', () => {
  const s = serie({
    titulo: 'Tensei shitara Slime Datta Ken 4th Season', malId: 59970, confianza: 0.6,
    media: media(1, 'Tensei Shitara Slime Datta Ken 4th Season Part 3', { malId: 61000 }),
  });
  const a = accionRepasoMal(s, [media(182205, 'Tensei Shitara Slime Datta Ken 4th Season Part 1 & 2', { malId: 59970 })]);
  assert.equal(a.tipo === 'corregir' && a.despues.anilistId, 182205);
});

test('si AniList no trae obras (las adultas ya vienen filtradas) o no se preguntó, no se toca', () => {
  const s = serie({ malId: 40750, media: media(5, 'Otra', { malId: 1 }) });
  assert.deepEqual(accionRepasoMal(s, []), { tipo: 'sin-cambios' });
  assert.deepEqual(accionRepasoMal(s, undefined), { tipo: 'sin-cambios' });
});

test('si la elegida es la misma obra vinculada (malId desconocido en la guardada), se confirma', () => {
  const s = serie({ titulo: 'SBR 2nd & 3rd', malId: 61469, confianza: 0.86, media: media(210482, 'SBR 2nd & 3rd', { malId: null }) });
  const obras = [media(190327, 'SBR 1st STAGE', { malId: 61469, episodios: 1 }), media(210482, 'SBR 2nd & 3rd', { malId: 61469 })];
  assert.deepEqual(accionRepasoMal(s, obras), { tipo: 'confirmar' });
});

test('malIdsAPreguntar: solo los que no coinciden con la obra vinculada, sin repetir', () => {
  const a = serie({ aid: 1, malId: 5, media: media(10, 'A', { malId: 5 }) });
  const b = serie({ aid: 2, malId: 6, media: media(11, 'B', { malId: 7 }) });
  const c = serie({ aid: 3, malId: 6, media: media(12, 'C', { malId: null }) });
  const d = serie({ aid: 4, malId: null });
  assert.deepEqual(malIdsAPreguntar([a, b, c, d]), [6]);
});
