import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Desafio, FuenteCambio, SinConexion, SinRed } from '../../../core/src/errors.ts';
import type { EntradaEmision, SerieFuente } from './datos.ts';
import { catalogoDeEmision, comprobarAgenda, type DepsComprobar } from './comprobarAgenda.ts';

const entrada = (anilistId: number, tituloRomaji: string, emiteEn = 100): EntradaEmision => ({
  anilistId, episodio: 1, emiteEn, tituloRomaji, tituloIngles: null, portada: null, banner: null, formato: 'TV', sinonimos: [],
  aid: null, slug: null, tituloSerie: null, estado: null, malId: null, relaciones: [], vinculada: false, comprobadoEn: null,
});
const FRIEREN = { aid: 20, slug: 'sousou-no-frieren', title: 'Sousou no Frieren' };
const DIA = { desdeS: 0, hastaS: 1000 };
const SIN_FICHA = async () => ({ malId: null, episodios: 0 });

function deps(extra: Partial<DepsComprobar> = {}) {
  const guardadas: [number, SerieFuente | null][] = [];
  const avisadas: number[] = [];
  const d: DepsComprobar = {
    catalogoEmision: async () => [FRIEREN],
    resolver: (previos) => ({ buscar: async () => [], ficha: SIN_FICHA, candidatosPrevios: previos }),
    guardar: async (id, s) => void guardadas.push([id, s]),
    alResolver: (id) => void avisadas.push(id),
    cancelado: () => false,
    ahoraMs: () => 5000,
    ...extra,
  };
  return { d, guardadas, avisadas };
}

/** La búsqueda lanza el error asignado a ese título; los demás no encuentran nada. Anota lo buscado. */
function conFallos(errores: Record<string, Error>) {
  const buscados: string[] = [];
  const resolver: DepsComprobar['resolver'] = () => ({
    buscar: async (t) => {
      buscados.push(t);
      const error = errores[t];
      if (error) throw error;
      return [];
    },
    ficha: SIN_FICHA,
  });
  return { resolver, buscados };
}

/** Obras 1, 2, 3… con esos títulos, en orden de emisión. */
const obras = (...titulos: string[]) => titulos.map((t, i) => entrada(i + 1, t, 100 + i));

test('resuelve cada obra pendiente contra el catálogo, la guarda y avisa', async () => {
  const { d, guardadas, avisadas } = deps();
  const fin = await comprobarAgenda([entrada(1, 'Sousou no Frieren'), entrada(2, 'Nada')], () => DIA, d);
  assert.deepEqual(guardadas, [[1, { aid: 20, slug: FRIEREN.slug, titulo: FRIEREN.title }], [2, null]]);
  assert.deepEqual(avisadas, [1, 2]);
  assert.equal(fin, 'completa');
});

test('sin nada pendiente: completa, sin pedir el catálogo', async () => {
  let pedido = 0;
  const { d } = deps({ catalogoEmision: async () => (pedido++, []) });
  assert.equal(await comprobarAgenda([{ ...entrada(1, 'Nada'), vinculada: true }], () => DIA, d), 'completa');
  assert.equal(pedido, 0);
});

test('cancelada de entrada: no pide ni el catálogo', async () => {
  let pedido = 0;
  const { d, guardadas } = deps({ cancelado: () => true, catalogoEmision: async () => (pedido++, []) });
  assert.equal(await comprobarAgenda(obras('Nada'), () => DIA, d), 'cancelada');
  assert.equal(pedido, 0);
  assert.deepEqual(guardadas, []);
});

test('cancelada mientras llega el catálogo: no busca nada', async () => {
  let cancelado = false;
  const { resolver, buscados } = conFallos({});
  const { d, guardadas } = deps({ resolver, cancelado: () => cancelado, catalogoEmision: async () => ((cancelado = true), []) });
  assert.equal(await comprobarAgenda(obras('Nada'), () => DIA, d), 'cancelada');
  assert.deepEqual(buscados, []);
  assert.deepEqual(guardadas, []);
});

test('cancelada a media comprobación (salir de la pantalla): guarda lo ya sabido, no avisa ni sigue', async () => {
  const { d, guardadas, avisadas } = deps();
  d.cancelado = () => guardadas.length >= 1;
  assert.equal(await comprobarAgenda(obras('Nada', 'Otra'), () => DIA, d), 'cancelada');
  assert.equal(guardadas.length, 1);
  assert.deepEqual(avisadas, []);
});

for (const error of [new SinConexion(), new Desafio()]) {
  test(`${error.name}: se para al momento, sin recordar nada falso`, async () => {
    const { resolver, buscados } = conFallos({ Nada: error });
    const { d, guardadas, avisadas } = deps({ resolver });
    assert.equal(await comprobarAgenda(obras('Nada', 'Otra'), () => DIA, d), 'incompleta');
    assert.deepEqual(buscados, ['Nada']);
    assert.deepEqual(guardadas, []);
    assert.deepEqual(avisadas, []);
  });
}

test('una serie rota (FuenteCambio) no bloquea a las siguientes, y no se recuerda', async () => {
  const { resolver } = conFallos({ Rota: new FuenteCambio() });
  const { d, guardadas, avisadas } = deps({ resolver });
  assert.equal(await comprobarAgenda(obras('Una', 'Rota', 'Otra'), () => DIA, d), 'incompleta');
  assert.deepEqual(guardadas, [[1, null], [3, null]]);
  assert.deepEqual(avisadas, [1, 3]);
});

test('un 5xx en una obra (SinRed) la salta y sigue con las siguientes', async () => {
  const { resolver } = conFallos({ Rota: new SinRed() });
  const { d, guardadas, avisadas } = deps({ resolver });
  assert.equal(await comprobarAgenda(obras('Una', 'Rota', 'Otra', 'Más'), () => DIA, d), 'incompleta');
  assert.deepEqual(guardadas, [[1, null], [3, null], [4, null]]);
  assert.deepEqual(avisadas, [1, 3, 4]);
});

test('tres fallos seguidos: se para', async () => {
  const roto = new FuenteCambio();
  const { resolver, buscados } = conFallos({ R1: roto, R2: roto, R3: roto });
  const { d, guardadas } = deps({ resolver });
  assert.equal(await comprobarAgenda(obras('R1', 'R2', 'R3', 'Otra'), () => DIA, d), 'incompleta');
  assert.deepEqual(buscados, ['R1', 'R2', 'R3']);
  assert.deepEqual(guardadas, []);
});

test('un acierto pone a cero la cuenta de fallos seguidos', async () => {
  const roto = new FuenteCambio();
  const { resolver } = conFallos({ R1: roto, R2: roto, R3: roto, R4: roto });
  const { d, guardadas } = deps({ resolver });
  assert.equal(await comprobarAgenda(obras('R1', 'R2', 'Una', 'R3', 'R4', 'Otra'), () => DIA, d), 'incompleta');
  assert.deepEqual(guardadas, [[3, null], [6, null]]);
});

test('sin catálogo (falla) sigue, solo con la búsqueda', async () => {
  const { d, guardadas } = deps({ catalogoEmision: async () => Promise.reject(new Error('x')) });
  assert.equal(await comprobarAgenda([entrada(2, 'Nada')], () => DIA, d), 'completa');
  assert.deepEqual(guardadas, [[2, null]]);
});

test('catalogoDeEmision pide páginas hasta una incompleta o vacía, con tope', async () => {
  const llenas = (n: number) => Array.from({ length: 20 }, (_, i) => ({ aid: n * 100 + i, slug: `s${n}-${i}`, title: 'x' }));
  const pedidas: number[] = [];
  const r = await catalogoDeEmision(async (n) => (pedidas.push(n), n < 3 ? llenas(n) : llenas(n).slice(0, 2)));
  assert.deepEqual(pedidas, [1, 2, 3]);
  assert.equal(r.length, 42);
  const tope: number[] = [];
  await catalogoDeEmision(async (n) => (tope.push(n), llenas(n)), 4);
  assert.deepEqual(tope, [1, 2, 3, 4]);
});

test('lo que está en el catálogo sale antes que cualquier búsqueda, aunque se emita después', async () => {
  const pasos: string[] = [];
  const { d } = deps({
    resolver: () => ({ buscar: async (t) => (pasos.push(`buscar ${t}`), []), ficha: SIN_FICHA }),
    alResolver: (id) => void pasos.push(`sale ${id}`),
  });
  assert.equal(await comprobarAgenda(obras('Nada', 'Otra', 'Sousou no Frieren'), () => DIA, d), 'completa');
  assert.deepEqual(pasos, ['sale 3', 'buscar Nada', 'sale 1', 'buscar Otra', 'sale 2']);
});

test('si se elige otro día a media comprobación, sus obras pasan delante', async () => {
  let dia = DIA;
  const { resolver, buscados } = conFallos({});
  const { d } = deps({ resolver, alResolver: () => void (dia = { desdeS: 1000, hastaS: 2000 }) });
  await comprobarAgenda([entrada(1, 'Hoy A', 1), entrada(2, 'Hoy B', 2), entrada(3, 'Mañana', 1500)], () => dia, d);
  assert.deepEqual(buscados, ['Hoy A', 'Mañana', 'Hoy B']);
});
