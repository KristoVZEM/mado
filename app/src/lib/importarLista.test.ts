import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Desafio, SinConexion } from '../../../core/src/errors.ts';
import type { EntradaLista, EstadoLocal, MediaAnilist, ResultadoBusqueda } from '../../../core/src/index.ts';
import type { Importacion, ResultadoImportar } from './datos.ts';
import { bajadaInicial, importarLista, type AvanceImportacion, type DepsImportarLista } from './importarLista.ts';

const TITULOS = ['Mushishi', 'Trigun', 'Baccano', 'Noragami', 'Gintama', 'Haikyuu', 'Kaiba', 'Planetes', 'Monster', 'Hyouka', 'Durarara', 'Toradora'];
const titulo = (id: number) => TITULOS[id - 1]!;
const media = (id: number, o: Partial<MediaAnilist> = {}): MediaAnilist => ({
  anilistId: id, malId: id * 10, tituloRomaji: titulo(id), tituloIngles: null, tituloNativo: null, sinopsis: null,
  generos: [], formato: 'TV', estudio: null, puntuacion: null, episodios: 12, estado: 'FINISHED', portada: null, banner: null,
  siguienteEp: null, siguienteEn: null, sinonimos: [], anio: 2020, duracion: null, relaciones: [], ...o,
});
const entrada = (id: number, o: Partial<EntradaLista> = {}): EntradaLista => ({
  anilistId: id, estado: 1, actualizado: 500, progreso: 3, malId: id * 10, adulto: false, titulo: titulo(id), ...o,
});

/** Una fuente que tiene cada obra con su título y su malId, salvo lo que se cambie. */
function entorno(o: {
  medias?: MediaAnilist[];
  pendientes?: (ids: number[]) => number[];
  importar?: (i: Importacion) => ResultadoImportar;
  buscar?: (t: string) => void;
  episodios?: number;
  /** Obras sin página propia en la fuente. */
  sinPagina?: number[];
  cancelado?: () => boolean;
  ahoraMs?: () => number;
} = {}) {
  const medias = o.medias ?? TITULOS.map((_, i) => media(i + 1));
  const importadas: Importacion[] = [];
  const descartes: [number, string][] = [];
  const lotes: number[][] = [];
  const sueltas: number[] = [];
  const avances: AvanceImportacion[] = [];
  let refrescos = 0;
  const deps: DepsImportarLista = {
    pendientes: async (ids) => (o.pendientes ? o.pendientes(ids) : ids),
    obrasPorMal: async (ids) => {
      lotes.push([...ids]);
      return new Map(ids.map((m) => [m, medias.filter((x) => x.malId === m)]));
    },
    obra: async (id) => (sueltas.push(id), medias.find((m) => m.anilistId === id) ?? null),
    buscar: async (t) => {
      o.buscar?.(t);
      const m = medias.find((x) => x.tituloRomaji === t && !o.sinPagina?.includes(x.anilistId));
      return m ? [{ aid: m.anilistId + 1000, slug: String(m.malId), title: t } as ResultadoBusqueda] : [];
    },
    ficha: async (slug) => ({
      malId: Number(slug), anio: 2020,
      episodes: Array.from({ length: o.episodios ?? 12 }, (_, i) => ({ id: i, number: i + 1 })),
    }),
    importar: async (i) => (importadas.push(i), o.importar ? o.importar(i) : 'anadida'),
    descartar: async (id, _t, motivo) => void descartes.push([id, motivo]),
    refrescar: () => void refrescos++,
    alAvanzar: (a) => void avances.push({ ...a }),
    cancelado: o.cancelado ?? (() => false),
    ahoraMs: o.ahoraMs ?? (() => 0),
  };
  return { deps, importadas, descartes, lotes, sueltas, avances, refrescos: () => refrescos };
}

test('trae las que faltan por orden de estado, sin las adultas', async () => {
  const estados: EstadoLocal[] = [4, 3, 2, 5, 1];
  const e = entorno();
  const lista = [...estados.map((estado, i) => entrada(i + 1, { estado })), entrada(6, { adulto: true })];
  const r = await importarLista(lista, e.deps);
  assert.deepEqual(e.importadas.map((i) => i.medias[0]!.anilistId), [5, 4, 3, 2, 1]);
  assert.deepEqual(r, { fin: 'completa', total: 5, hechas: 5, anadidas: 5, noAnadidas: 0 });
  assert.deepEqual(e.avances.at(-1), { total: 5, hechas: 5, anadidas: 5, noAnadidas: 0 });
});

test('solo busca lo pendiente: una pasada nueva sigue donde quedó la anterior', async () => {
  const e = entorno({ pendientes: (ids) => ids.filter((i) => i === 2) });
  const r = await importarLista([entrada(1), entrada(2)], e.deps);
  assert.deepEqual(e.importadas.map((i) => i.aid), [1002]);
  assert.equal(r.total, 1);
});

test('pide las obras de 10 en 10 por malId y de una en una las que no tienen', async () => {
  const e = entorno();
  await importarLista(TITULOS.map((_, i) => entrada(i + 1, i === 11 ? { malId: null } : {})), e.deps);
  // La última petición es de la 12: su página sí trae malId y se mira de qué obra es.
  assert.deepEqual(e.lotes.map((l) => l.length), [10, 1, 1]);
  assert.deepEqual(e.sueltas, [12]);
});

test('lo que baja es lo que dice AniList, con su hora', async () => {
  const e = entorno();
  await importarLista([entrada(1, { estado: 5 })], e.deps);
  assert.deepEqual(e.importadas[0]!.bajada, { aid: 1001, estado: 5, estadoEn: 500, progreso: 3 });
});

test('anota por qué no se añade cada una', async () => {
  const e = entorno({
    medias: [media(1), media(3), media(4)],
    importar: (i) => (i.aid === 1003 ? 'otra_parte' : i.aid === 1004 ? 'quitada' : 'anadida'),
  });
  // La 2 no existe ya en AniList; la fuente no encuentra la 5 porque su título no da resultados.
  const sin5 = { ...e.deps, obra: async (id: number) => (id === 5 ? media(5) : null) };
  const r = await importarLista([1, 2, 3, 4, 5].map((i) => entrada(i)), sin5);
  assert.deepEqual(e.descartes, [[2, 'sin_confirmar'], [3, 'otra_parte'], [4, 'quitada'], [5, 'no_esta']]);
  assert.deepEqual(r, { fin: 'completa', total: 5, hechas: 5, anadidas: 1, noAnadidas: 3 }, 'una quitada no cuenta como no añadida');
});

const P1 = media(1, { relaciones: [{ anilistId: 2, tipo: 'SEQUEL', titulo: '', portada: null }] });
const P2 = media(2, { episodios: 13, sinonimos: [titulo(1)], relaciones: [{ anilistId: 1, tipo: 'PREQUEL', titulo: '', portada: null, malId: 10 }] });

test('con partes: una sola alta con las entradas de todas', async () => {
  const e = entorno({ medias: [P1, P2], episodios: 25, sinPagina: [2] });
  const r = await importarLista([entrada(1, { estado: 3, progreso: 12 }), entrada(2, { progreso: 4 })], e.deps);
  assert.equal(e.importadas.length, 1);
  assert.deepEqual(e.importadas[0]!.bajada.tramos, [{ desde: 1, progreso: 12 }, { desde: 13, progreso: 4 }]);
  assert.equal(e.importadas[0]!.bajada.estado, 1);
  assert.deepEqual([r.hechas, r.anadidas], [2, 1]);
});

test('sin la primera parte en la lista no se añade: la sincronización la crearía en AniList', () => {
  const partes = [{ anilistId: 1, desde: 1, hasta: 12 }, { anilistId: 2, desde: 13, hasta: 25 }];
  assert.equal(bajadaInicial(7, [P1, P2], partes, new Map([[2, entrada(2)]])), null);
  assert.notEqual(bajadaInicial(7, [P1, P2], partes, new Map([[1, entrada(1)]])), null);
});

test('se para sin conexión o con un desafío, y no anota nada', async () => {
  for (const error of [new SinConexion('x'), new Desafio('x')]) {
    const e = entorno({ buscar: (t) => { if (t === titulo(2)) throw error; } });
    const r = await importarLista([entrada(1), entrada(2), entrada(3)], e.deps);
    assert.deepEqual([r.fin, r.hechas, e.descartes.length], ['incompleta', 1, 0]);
  }
});

test('otro fallo salta la obra; con tres seguidos se para', async () => {
  const uno = entorno({ buscar: (t) => { if (t === titulo(2)) throw new Error('500'); } });
  const r1 = await importarLista([entrada(1), entrada(2), entrada(3)], uno.deps);
  assert.deepEqual([r1.fin, r1.hechas, r1.anadidas], ['incompleta', 2, 2]);
  let intentos = 0;
  const todos = entorno({ buscar: () => { intentos++; throw new Error('500'); } });
  const r2 = await importarLista([1, 2, 3, 4, 5].map((i) => entrada(i)), todos.deps);
  assert.deepEqual([r2.fin, r2.hechas, intentos], ['incompleta', 0, 3]);
});

test('se puede cancelar entre una obra y la siguiente', async () => {
  const e = entorno({ cancelado: () => e.importadas.length >= 1 });
  const r = await importarLista([entrada(1), entrada(2)], e.deps);
  assert.deepEqual([r.fin, r.hechas], ['cancelada', 1]);
});

test('refresca las pantallas cada 5 s como mucho y una vez más al terminar', async () => {
  let ahora = 0;
  const e = entorno({ ahoraMs: () => (ahora += 1000) });
  await importarLista([1, 2, 3, 4, 5, 6, 7].map((i) => entrada(i)), e.deps);
  assert.equal(e.refrescos(), 3); // con la 1.ª (1 s), la 6.ª (6 s) y al final
  const nada = entorno({ importar: () => 'otra_parte' });
  await importarLista([entrada(1)], nada.deps);
  assert.equal(nada.refrescos(), 0);
});
