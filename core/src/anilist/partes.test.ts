import assert from 'node:assert/strict';
import { test } from 'node:test';
import { detectarPartes, sobranEpisodios, type ObraParte } from './partes.ts';

const del = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const obra = (anilistId: number, episodios: number | null, o: Partial<ObraParte> = {}): ObraParte => ({
  anilistId, malId: anilistId * 10, episodios, estado: 'FINISHED', siguienteEp: null, ...o,
});
const cadena = (...eps: number[]) => eps.map((n, i) => obra(i + 1, n));

// Medidas en la base del usuario el 2026-12-27: [serie, episodios de la página, primera parte, secuela].
const JUNTAS: [string, number[], number, number][] = [
  ['SAO War of Underworld', del(0, 23), 12, 11],
  ['DanMachi IV', del(1, 22), 11, 11],
  ['Re:Zero 2', del(1, 25), 13, 12],
  ['Maou Gakuin II', del(1, 24), 12, 12],
  ['BokuYaba', del(1, 25), 12, 13],
  ['Mushoku Tensei', [...del(1, 23), 17.5], 11, 12],
  ['Mushoku Tensei II', del(0, 24), 13, 12],
  ['Slime 2', del(1, 24), 12, 12],
  ['Spy x Family', del(1, 25), 12, 13],
  ['Haikyuu To the Top', del(1, 25), 13, 12],
  ['Hataraku 2', del(1, 24), 12, 12],
];
for (const [nombre, numeros, a, b] of JUNTAS) {
  test(`reparte ${nombre}`, () => {
    const base = nombre === 'Mushoku Tensei II' ? 0 : 1;
    assert.deepEqual(detectarPartes(numeros, 10, cadena(a, b)), {
      tipo: 'partes',
      partes: [
        { anilistId: 1, desde: base, hasta: base + a - 1 },
        { anilistId: 2, desde: base + a, hasta: base + a + b - 1 },
      ],
    });
  });
}

const SUELTAS: [string, number[], number[]][] = [
  ['Boku no Hero Academia 2', del(0, 26), [25, 25]],
  ['Elf-san', del(1, 14), [12]],
  ['Arifureta 2', del(1, 13), [12, 16]],
  ['91 Days', del(1, 13), [12]],
  ['Black Clover', del(1, 171), [170, 13]],
  ['Bokutachi no Remake', del(1, 13), [12]],
];
for (const [nombre, numeros, eps] of SUELTAS) {
  test(`no reparte ${nombre}: solo sobran especiales`, () => {
    assert.deepEqual(detectarPartes(numeros, 10, cadena(...eps)), { tipo: 'ninguna' });
  });
}

test('reparte tres partes', () => {
  const r = detectarPartes(del(1, 38), 10, cadena(12, 12, 14));
  assert.deepEqual(r.tipo === 'partes' && r.partes.map((p) => [p.desde, p.hasta]), [[1, 12], [13, 24], [25, 38]]);
});

test('la página tiene que ser la de la primera parte y numerar seguido', () => {
  assert.deepEqual(detectarPartes(del(1, 25), 99, cadena(12, 13)), { tipo: 'ninguna' }, 'otro malId');
  assert.deepEqual(detectarPartes(del(1, 25), null, cadena(12, 13)), { tipo: 'ninguna' }, 'sin malId');
  assert.deepEqual(detectarPartes(del(14, 25), 10, cadena(13, 12)), { tipo: 'ninguna' }, 'no empieza en el 1');
  assert.deepEqual(detectarPartes([...del(1, 10), ...del(12, 26)], 10, cadena(12, 13)), { tipo: 'ninguna' }, 'con un hueco');
});

const enEmision = (episodios: number | null, siguienteEp: number | null) =>
  [obra(1, 12), obra(2, episodios, { estado: 'RELEASING', siguienteEp })];

test('última parte en emisión: vale si la página va al día o un episodio por detrás', () => {
  const esperado = { tipo: 'partes', partes: [{ anilistId: 1, desde: 1, hasta: 12 }, { anilistId: 2, desde: 13, hasta: 25 }] };
  assert.deepEqual(detectarPartes(del(1, 16), 10, enEmision(13, 5)), esperado);
  assert.deepEqual(detectarPartes(del(1, 15), 10, enEmision(13, 5)), esperado);
  const sinTotal = detectarPartes(del(1, 16), 10, enEmision(null, 5));
  assert.equal(sinTotal.tipo === 'partes' && sinTotal.partes[1]!.hasta, null);
});

test('última parte en emisión: con dudas no decide', () => {
  const indeciso = { tipo: 'indeciso' };
  assert.deepEqual(detectarPartes(del(1, 13), 10, enEmision(13, 2)), indeciso, 'uno de más puede ser un especial');
  assert.deepEqual(detectarPartes(del(1, 14), 10, enEmision(13, 3)), indeciso, 'dos, también');
  assert.deepEqual(detectarPartes(del(1, 16), 10, enEmision(13, 9)), indeciso, 'la página va muy por detrás');
  assert.deepEqual(detectarPartes(del(0, 16), 10, enEmision(13, 5)), indeciso, 'el 0 deja dos lecturas');
  assert.deepEqual(detectarPartes(del(1, 16), 10, enEmision(13, null)), indeciso, 'AniList no dice cuántos van');
});

test('sin el total de una parte terminada no decide', () => {
  assert.deepEqual(detectarPartes(del(1, 25), 10, [obra(1, null), obra(2, 13)]), { tipo: 'indeciso' });
  assert.deepEqual(detectarPartes(del(1, 25), 10, [obra(1, 12), obra(2, null)]), { tipo: 'indeciso' });
});

test('sobranEpisodios mira los enteros desde el 1', () => {
  assert.equal(sobranEpisodios(del(1, 25), 12), true);
  assert.equal(sobranEpisodios([...del(0, 12), 7.5], 12), false);
  assert.equal(sobranEpisodios(del(1, 25), null), false);
});
