import assert from 'node:assert/strict';
import { test } from 'node:test';
import { aEstadoLocal, MAX_PROGRESO, planificar, STATUS, type LocalSync, type Plan, type RemotoSync } from './sync.ts';

const local = (o: Partial<LocalSync> = {}): LocalSync => ({
  aid: 1, anilistId: 100, estado: null, actualizado: 0, progreso: 0, episodios: null, ...o,
});
const remoto = (o: Partial<RemotoSync> = {}): RemotoSync => ({
  anilistId: 100, estado: 1, actualizado: 0, progreso: 0, ...o,
});
const vacio = { subir: [], bajar: [], conflictos: 0 };

test('mapeo de estados: 1:1 y REPEATING cuenta como Viendo', () => {
  assert.deepEqual([1, 2, 3, 4, 5].map((e) => STATUS[e as 1]), ['CURRENT', 'PLANNING', 'COMPLETED', 'DROPPED', 'PAUSED']);
  assert.equal(aEstadoLocal('COMPLETED'), 3);
  assert.equal(aEstadoLocal('REPEATING'), 1);
  assert.equal(aEstadoLocal('ALGO'), null);
});

test('sin nada que sincronizar no hace nada', () => {
  assert.deepEqual(planificar([], []), vacio);
  assert.deepEqual(planificar([], [remoto()]), vacio, 'una entrada remota sin serie vinculada se ignora');
  assert.deepEqual(planificar([local({ progreso: 3 })], []), vacio, 'progreso sin estado no crea nada en AniList');
});

test('solo en AniList (la serie ya está vinculada): baja estado con su hora y progreso', () => {
  const p = planificar([local()], [remoto({ estado: 3, actualizado: 5000, progreso: 12 })]);
  assert.deepEqual(p.bajar, [{ aid: 1, estado: 3, estadoEn: 5000, progreso: 12 }]);
  assert.deepEqual(p.subir, []);
});

test('solo en local con estado: crea en AniList con estado y progreso', () => {
  const p = planificar([local({ estado: 2, progreso: 0 })], []);
  assert.deepEqual(p.subir, [{ anilistId: 100, estado: 2 }]);
  const q = planificar([local({ estado: 1, progreso: 4 })], []);
  assert.deepEqual(q.subir, [{ anilistId: 100, estado: 1, progreso: 4 }]);
  assert.deepEqual(q.bajar, []);
});

test('iguales: no hace nada', () => {
  assert.deepEqual(planificar([local({ estado: 1, progreso: 5 })], [remoto({ estado: 1, progreso: 5 })]), vacio);
});

test('estado distinto: gana el más reciente y cuenta como conflicto', () => {
  const l = local({ estado: 1, actualizado: 2000 });
  const gana_local = planificar([l], [remoto({ estado: 4, actualizado: 1000 })]);
  assert.deepEqual(gana_local, { subir: [{ anilistId: 100, estado: 1 }], bajar: [], conflictos: 1 });
  const gana_remoto = planificar([l], [remoto({ estado: 4, actualizado: 3000 })]);
  assert.deepEqual(gana_remoto, { subir: [], bajar: [{ aid: 1, estado: 4, estadoEn: 3000 }], conflictos: 1 });
});

test('estado distinto con empate de hora: gana AniList', () => {
  const p = planificar([local({ estado: 1, actualizado: 1000 })], [remoto({ estado: 5, actualizado: 1000 })]);
  assert.deepEqual(p.bajar, [{ aid: 1, estado: 5, estadoEn: 1000 }]);
  assert.deepEqual(p.subir, []);
});

test('una fila local sin hora (0) pierde frente a AniList', () => {
  const p = planificar([local({ estado: 2, actualizado: 0 })], [remoto({ estado: 3, actualizado: 1 })]);
  assert.equal(p.bajar[0]?.estado, 3);
});

test('progreso: gana el mayor y nunca retrocede', () => {
  const l_mas = planificar([local({ estado: 1, progreso: 8 })], [remoto({ estado: 1, progreso: 5 })]);
  assert.deepEqual(l_mas, { subir: [{ anilistId: 100, progreso: 8 }], bajar: [], conflictos: 0 });
  const r_mas = planificar([local({ estado: 1, progreso: 5 })], [remoto({ estado: 1, progreso: 8 })]);
  assert.deepEqual(r_mas, { subir: [], bajar: [{ aid: 1, progreso: 8 }], conflictos: 0 });
});

test('estado y progreso se resuelven por separado', () => {
  const p = planificar(
    [local({ estado: 1, actualizado: 9000, progreso: 3 })],
    [remoto({ estado: 5, actualizado: 1000, progreso: 10 })],
  );
  assert.deepEqual(p.subir, [{ anilistId: 100, estado: 1 }]);
  assert.deepEqual(p.bajar, [{ aid: 1, progreso: 10 }]);
});

test('local sin estado pero con episodios vistos y entrada remota: sube solo el progreso mayor', () => {
  const p = planificar([local({ estado: null, progreso: 9 })], [remoto({ estado: 1, progreso: 4, actualizado: 7 })]);
  assert.deepEqual(p.bajar, [{ aid: 1, estado: 1, estadoEn: 7 }]);
  assert.deepEqual(p.subir, [{ anilistId: 100, progreso: 9 }]);
});

test('Completado con progreso menor al total: se completa en ambos lados', () => {
  const p = planificar([local({ estado: 3, actualizado: 9, progreso: 10, episodios: 12 })], [remoto({ estado: 3, progreso: 10 })]);
  assert.deepEqual(p.subir, [{ anilistId: 100, progreso: 12 }]);
  assert.deepEqual(p.bajar, [{ aid: 1, progreso: 12 }]);
});

test('Completado sin total conocido no inventa progreso', () => {
  const p = planificar([local({ estado: 3, progreso: 10, episodios: null })], [remoto({ estado: 3, progreso: 10 })]);
  assert.deepEqual(p, vacio);
});

test('REPEATING en AniList equivale a Viendo y no genera cambios si local ya es Viendo', () => {
  const r = { anilistId: 100, estado: aEstadoLocal('REPEATING')!, actualizado: 5, progreso: 3 };
  assert.deepEqual(planificar([local({ estado: 1, progreso: 3 })], [r]), vacio);
});

test('dos series locales con la misma obra: solo cuenta la de menor aid', () => {
  const p = planificar(
    [local({ aid: 7, estado: 2 }), local({ aid: 3, estado: 1 })],
    [],
  );
  assert.deepEqual(p.subir, [{ anilistId: 100, estado: 1 }]);
});

test('el progreso se acota a MAX_PROGRESO', () => {
  const p = planificar([local()], [remoto({ estado: 1, progreso: MAX_PROGRESO + 50 })]);
  assert.equal(p.bajar[0]?.progreso, MAX_PROGRESO);
});

test('varias series: un plan con todas, en orden de aid', () => {
  const p = planificar(
    [local({ aid: 2, anilistId: 200, estado: 1 }), local({ aid: 1, anilistId: 100 })],
    [remoto({ anilistId: 100, estado: 3, actualizado: 4 })],
  );
  assert.deepEqual(p.bajar.map((b) => b.aid), [1]);
  assert.deepEqual(p.subir.map((s) => s.anilistId), [200]);
});

test('un progreso local mayor que el total de episodios (numeración corrida) se acota y no se sube', () => {
  // animeav1 numera el 2.º cour como 14..25; AniList tiene 13 episodios en esa obra.
  const p = planificar([local({ estado: 1, progreso: 25, episodios: 13 })], [remoto({ estado: 1, progreso: 13 })]);
  assert.deepEqual(p, vacio);
  const nueva = planificar([local({ estado: 1, progreso: 25, episodios: 13 })], []);
  assert.deepEqual(nueva.subir, [{ anilistId: 100, estado: 1, progreso: 13 }]);
  assert.deepEqual(nueva.bajar, []);
});

test('con el total desconocido el progreso local no se acota', () => {
  const p = planificar([local({ estado: 1, progreso: 25, episodios: null })], []);
  assert.deepEqual(p.subir, [{ anilistId: 100, estado: 1, progreso: 25 }]);
});

/** Spy x Family: 1-12 y 13-25. `p` son los vistos de cada parte. */
const conPartes = (p: [number, number], o: Partial<LocalSync> = {}): LocalSync =>
  local({
    progreso: p[0] === 12 ? 12 + p[1] : p[0],
    episodios: 25,
    partes: [
      { anilistId: 100, desde: 1, progreso: p[0], episodios: 12, ultimoVisto: p[0] === 12 },
      { anilistId: 200, desde: 13, progreso: p[1], episodios: 13, ultimoVisto: p[1] === 13 },
    ],
    ...o,
  });
const r1 = (o: Partial<RemotoSync> = {}) => remoto({ anilistId: 100, ...o });
const r2 = (o: Partial<RemotoSync> = {}) => remoto({ anilistId: 200, ...o });

test('partes: hasta el 18 de 25, la primera queda completada y la segunda en el 6', () => {
  const p = planificar([conPartes([12, 6], { estado: 1 })], [r1({ estado: 1, progreso: 12 })]);
  assert.deepEqual(p, {
    subir: [{ anilistId: 100, estado: 3 }, { anilistId: 200, estado: 1, progreso: 6 }], bajar: [], conflictos: 0,
  });
});

test('partes: una segunda parte sin empezar no se crea', () => {
  const p = planificar([conPartes([5, 0], { estado: 1 })], []);
  assert.deepEqual(p.subir, [{ anilistId: 100, estado: 1, progreso: 5 }]);
});

test('partes: bajar solo la segunda marca sus episodios de la página', () => {
  const p = planificar([conPartes([12, 0], { estado: 1 })], [r1({ estado: 3, progreso: 12 }), r2({ estado: 1, progreso: 6 })]);
  assert.deepEqual(p, { subir: [], bajar: [{ aid: 1, tramos: [{ desde: 13, progreso: 6 }] }], conflictos: 0 });
});

test('partes: sin estado local, la primera completada y la segunda ausente es Viendo', () => {
  const p = planificar([conPartes([0, 0])], [r1({ estado: 3, progreso: 12, actualizado: 7 })]);
  assert.deepEqual(p, { subir: [], bajar: [{ aid: 1, estado: 1, estadoEn: 7, tramos: [{ desde: 1, progreso: 12 }] }], conflictos: 0 });
});

test('partes: Completado con la segunda vista entera la sube', () => {
  const p = planificar([conPartes([12, 13], { estado: 3 })], [r1({ estado: 3, progreso: 12, actualizado: 99 })]);
  assert.deepEqual(p, { subir: [{ anilistId: 200, estado: 3, progreso: 13 }], bajar: [], conflictos: 0 });
});

test('partes: Completado con huecos, pero con el último visto, completa la segunda', () => {
  const l = conPartes([12, 9], { estado: 3 });
  l.partes![1]!.ultimoVisto = true;
  const p = planificar([l], [r1({ estado: 3, progreso: 12 })]);
  assert.deepEqual(p.subir, [{ anilistId: 200, estado: 3, progreso: 13 }]);
  assert.deepEqual(p.bajar, [{ aid: 1, tramos: [{ desde: 13, progreso: 13 }] }]);
});

test('partes: Completado sin haber visto la segunda no la inventa ni baja la serie a Viendo', () => {
  for (const vistos of [0, 1]) {
    const p = planificar([conPartes([12, vistos], { estado: 3 })], [r1({ estado: 3, progreso: 12, actualizado: 99 })]);
    assert.deepEqual(p, vacio, `${vistos} vistos`);
  }
});

test('partes: todas completadas en AniList completan la serie', () => {
  const p = planificar(
    [conPartes([12, 3], { estado: 1, actualizado: 1 })],
    [r1({ estado: 3, progreso: 12 }), r2({ estado: 3, progreso: 13, actualizado: 5 })],
  );
  assert.deepEqual(p.bajar, [{ aid: 1, estado: 3, estadoEn: 5, tramos: [{ desde: 13, progreso: 13 }] }]);
  assert.deepEqual(p.subir, []);
});

test('partes: la segunda en Considerando no cambia el estado de lo que se está viendo', () => {
  const p = planificar([conPartes([5, 0], { estado: 1 })], [r1({ progreso: 5 }), r2({ estado: 2, actualizado: 99 })]);
  assert.deepEqual(p, vacio);
});

test('partes: la primera en Considerando y la segunda empezada: la primera se da por vista entera', () => {
  for (const estado of [1, 3, 4, 5] as const) {
    const sinVer = conPartes([0, 0], { estado: null });
    const plan = planificar([sinVer], [r1({ estado: 2, progreso: 0 }), r2({ estado, progreso: estado === 3 ? 13 : 4 })]);
    assert.deepEqual(plan.subir, [{ anilistId: 100, estado: 3, progreso: 12 }]);
    assert.equal(plan.bajar[0]!.estado, estado);
    assert.deepEqual(plan.bajar[0]!.tramos, [{ desde: 1, progreso: 12 }, { desde: 13, progreso: estado === 3 ? 13 : 4 }]);
  }
  const vistaAqui = planificar([conPartes([0, 4], { estado: 1, actualizado: 9_999_999 })], [r1({ estado: 2, progreso: 0 })]);
  assert.deepEqual(vistaAqui.subir, [{ anilistId: 100, estado: 3, progreso: 12 }, { anilistId: 200, estado: 1, progreso: 4 }]);
});

test('partes: la primera en Considerando espera al segundo episodio de la siguiente', () => {
  const considerando = r1({ estado: 2, progreso: 0 });
  for (const estado of [1, 4, 5] as const) {
    const con = (n: number) => planificar([conPartes([0, 0], { estado: null })], [considerando, r2({ estado, progreso: n })]).subir;
    assert.deepEqual(con(1), [], 'con uno visto no se toca');
    assert.deepEqual(con(2), [{ anilistId: 100, estado: 3, progreso: 12 }]);
  }
});

test('partes: la primera en Viendo sin episodios vistos también se completa; con alguno visto, no', () => {
  const con = (primera: number, segunda: number) =>
    planificar([conPartes([0, 0], { estado: null })], [r1({ estado: 1, progreso: primera }), r2({ estado: 1, progreso: segunda })]).subir;
  assert.deepEqual(con(0, 1), []);
  assert.deepEqual(con(0, 2), [{ anilistId: 100, estado: 3, progreso: 12 }]);
  assert.deepEqual(con(5, 2), [], 'dice por dónde va: se respeta');
  // Si no estaba en AniList, se crea ya completada.
  const nueva = planificar([conPartes([0, 2], { estado: 1 })], []).subir;
  assert.deepEqual(nueva, [{ anilistId: 100, estado: 3, progreso: 12 }, { anilistId: 200, estado: 1, progreso: 2 }]);
});

test('partes: la primera en Considerando se queda así si la segunda no está empezada', () => {
  const plan = planificar([conPartes([0, 0], { estado: null })], [r1({ estado: 2, progreso: 0 }), r2({ estado: 2, progreso: 0 })]);
  assert.deepEqual(plan.subir, []);
});

test('partes: con estados distintos gana el cambio más reciente', () => {
  const remotos = [r1({ estado: 3, progreso: 12, actualizado: 10 }), r2({ estado: 4, progreso: 3, actualizado: 50 })];
  const gana_remoto = planificar([conPartes([12, 3], { estado: 1, actualizado: 20 })], remotos);
  assert.deepEqual(gana_remoto, { subir: [], bajar: [{ aid: 1, estado: 4, estadoEn: 50 }], conflictos: 1 });
  const gana_local = planificar([conPartes([12, 3], { estado: 1, actualizado: 60 })], remotos);
  assert.deepEqual(gana_local, { subir: [{ anilistId: 200, estado: 1 }], bajar: [], conflictos: 1 });
});

/** Aplica un plan a los dos lados, como hacen Rust y AniList. */
function aplicado(l: LocalSync, rs: RemotoSync[], plan: Plan): [LocalSync, RemotoSync[]] {
  const nuevo = structuredClone(l);
  const b = plan.bajar[0];
  if (b?.estado !== undefined) [nuevo.estado, nuevo.actualizado] = [b.estado, b.estadoEn ?? 1000];
  for (const t of b?.tramos ?? []) {
    const p = nuevo.partes!.find((x) => x.desde === t.desde)!;
    p.progreso = t.progreso;
    p.ultimoVisto = p.progreso === p.episodios;
  }
  const remotos = new Map(rs.map((r) => [r.anilistId, { ...r }]));
  for (const s of plan.subir) {
    const r = remotos.get(s.anilistId) ?? remoto({ anilistId: s.anilistId });
    remotos.set(s.anilistId, { ...r, estado: s.estado ?? r.estado, progreso: s.progreso ?? r.progreso, actualizado: 1000 });
  }
  return [nuevo, [...remotos.values()]];
}

test('partes: sincronizar otra vez no cambia nada, en ninguna combinación', () => {
  const estados = [null, 1, 2, 3, 4, 5] as const;
  const vistos: [number, number][] = [[0, 0], [5, 0], [12, 0], [12, 6], [12, 13], [0, 1], [0, 2], [0, 4]];
  const primeras = [null, ...([1, 2, 3, 4, 5] as const).flatMap((e) => [0, 5, 12].map((n) => r1({ estado: e, progreso: n })))];
  const segundas = [null, ...([1, 2, 3, 4, 5] as const).flatMap((e) => [0, 1, 2, 6, 13].map((n) => r2({ estado: e, progreso: n })))];
  for (const estado of estados) for (const v of vistos) for (const a of primeras) for (const b of segundas) for (const actualizado of [0, 9]) {
    const rs = [a, b].filter((r) => r !== null).map((r) => ({ ...r, actualizado: 5 }));
    const l = conPartes(v, { estado, actualizado });
    const [l2, rs2] = aplicado(l, rs, planificar([l], rs));
    const segundo = planificar([l2], rs2);
    assert.deepEqual([segundo.subir, segundo.bajar], [[], []], JSON.stringify({ estado, v, a, b, actualizado }));
  }
});
