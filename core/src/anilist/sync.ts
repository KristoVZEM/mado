// Motor de sincronización de la lista con AniList. Es puro: recibe lo local y lo remoto y devuelve un
// plan. No toca la red ni la base. Las horas van en milisegundos.

/** Tope de episodios que una bajada marca como vistos (mismo que `MAX_PROGRESO` de Rust). */
export const MAX_PROGRESO = 5000;

/** 1 Viendo, 2 Considerando, 3 Completado, 4 Dropeado, 5 Pausado. */
export type EstadoLocal = 1 | 2 | 3 | 4 | 5;

export const STATUS: Record<EstadoLocal, string> = {
  1: 'CURRENT',
  2: 'PLANNING',
  3: 'COMPLETED',
  4: 'DROPPED',
  5: 'PAUSED',
};

/** `REPEATING` se trata como Viendo al bajar; nunca se escribe de vuelta. */
export function aEstadoLocal(status: string): EstadoLocal | null {
  if (status === 'REPEATING') return 1;
  const par = (Object.entries(STATUS) as [string, string][]).find(([, s]) => s === status);
  return par ? (Number(par[0]) as EstadoLocal) : null;
}

/** Una parte de una serie que animeav1 junta en una página y AniList cuenta como obra aparte. */
export interface ParteLocal {
  anilistId: number;
  /** Primer episodio de la página que es de esta parte. */
  desde: number;
  /** Episodios vistos seguidos a partir de `desde`. */
  progreso: number;
  /** `null`: se emite y no se sabe cuántos tendrá. */
  episodios: number | null;
  /** Si se vio el último, aunque haya huecos. */
  ultimoVisto: boolean;
}

/** Marca vistos `progreso` episodios de la página a partir de `desde`. */
export interface Tramo {
  desde: number;
  progreso: number;
}

export interface LocalSync {
  aid: number;
  anilistId: number;
  /** `null` si la serie no está en `siguiendo`. */
  estado: number | null;
  /** Hora del cambio de estado; 0 si no se conoce. */
  actualizado: number;
  /** Episodio entero más alto visto. */
  progreso: number;
  /** Total de episodios de la obra, si se conoce. */
  episodios: number | null;
  /** Solo si animeav1 junta varias obras: entonces `progreso` y `episodios` son los de la página entera. */
  partes?: ParteLocal[];
}

export interface RemotoSync {
  anilistId: number;
  estado: EstadoLocal;
  /** `updatedAt` de AniList ya convertido a milisegundos. */
  actualizado: number;
  progreso: number;
}

export interface Subida {
  anilistId: number;
  estado?: EstadoLocal;
  progreso?: number;
}

export interface Bajada {
  aid: number;
  estado?: EstadoLocal;
  /** Hora remota del estado (ms), para que local no parezca más nuevo de lo que es. */
  estadoEn?: number;
  progreso?: number;
  /** En lugar de `progreso`, para una serie con partes. */
  tramos?: Tramo[];
}

export interface Plan {
  subir: Subida[];
  bajar: Bajada[];
  /** Series cuyo estado difería en ambos lados. */
  conflictos: number;
}

/**
 * Reglas: el estado difiere -> gana el cambio más reciente (empate: AniList); el progreso -> gana el
 * mayor (nunca retrocede). Una serie Completada con progreso menor al total se completa. Solo existen
 * las series locales vinculadas: una entrada remota sin serie local se ignora. Si varias series locales
 * apuntan a la misma obra, cuenta la de menor `aid`. Una serie con partes sigue `planificarConPartes`.
 */
export function planificar(locales: readonly LocalSync[], remotos: readonly RemotoSync[]): Plan {
  const remoto = new Map(remotos.map((r) => [r.anilistId, r]));
  const vistas = new Set<number>();
  const plan: Plan = { subir: [], bajar: [], conflictos: 0 };

  for (const l of [...locales].sort((a, b) => a.aid - b.aid)) {
    if (vistas.has(l.anilistId)) continue;
    if (l.partes && l.partes.length > 1) {
      for (const p of l.partes) vistas.add(p.anilistId);
      planificarConPartes(l, l.partes, remoto, plan);
      continue;
    }
    vistas.add(l.anilistId);
    const r = remoto.get(l.anilistId);

    let estado: number | null;
    let estadoEn: number | undefined;
    if (r === undefined || l.estado === r.estado) {
      estado = l.estado ?? r?.estado ?? null;
    } else if (l.estado === null) {
      estado = r.estado;
      estadoEn = r.actualizado;
    } else {
      plan.conflictos++;
      if (l.actualizado > r.actualizado) {
        estado = l.estado;
      } else {
        estado = r.estado;
        estadoEn = r.actualizado;
      }
    }
    if (estado === null) continue; // sin estado en ningún lado no se crea nada

    // animeav1 a veces numera de corrido (el 2.º cour como 14..25) y AniList por obra: un progreso local
    // por encima del total conocido no es válido allí y no se sube ni se compara.
    const progresoLocal = l.episodios !== null ? Math.min(l.progreso, l.episodios) : l.progreso;
    let progreso = Math.min(Math.max(progresoLocal, r?.progreso ?? 0), MAX_PROGRESO);
    if (estado === 3 && l.episodios !== null && progreso < l.episodios) progreso = Math.min(l.episodios, MAX_PROGRESO);

    const bajar: Bajada = { aid: l.aid };
    if (estado !== l.estado) {
      bajar.estado = estado as EstadoLocal;
      if (estadoEn !== undefined) bajar.estadoEn = estadoEn;
    }
    if (progreso > l.progreso) bajar.progreso = progreso;
    if (bajar.estado !== undefined || bajar.progreso !== undefined) plan.bajar.push(bajar);

    const subir: Subida = { anilistId: l.anilistId };
    if (r === undefined) {
      subir.estado = estado as EstadoLocal;
      if (progreso > 0) subir.progreso = progreso;
    } else {
      if (estado !== r.estado) subir.estado = estado as EstadoLocal;
      if (progreso > r.progreso) subir.progreso = progreso;
    }
    if (subir.estado !== undefined || subir.progreso !== undefined) plan.subir.push(subir);
  }
  return plan;
}

/**
 * El estado de la serie según las entradas de sus partes: el de la última empezada, o el de la primera. Si esa está
 * Completada y queda otra detrás, la serie sigue en Viendo. `null` si no hay ninguna en la lista.
 */
function estadoCombinado(rs: readonly (RemotoSync | null)[]): EstadoLocal | null {
  let elegida = rs.findIndex((r) => r !== null);
  rs.forEach((r, i) => {
    if (r !== null && !sinEmpezar(r)) elegida = i;
  });
  const e = rs[elegida]?.estado ?? null;
  return e === 3 && elegida < rs.length - 1 ? 1 : e;
}

/**
 * Qué estado le toca en AniList a cada parte; `null` = no se toca ni se crea. Con la serie en Completado, una parte que
 * no es la primera solo cuenta si se vio de verdad: Mado llegó a completar series al acabar la primera parte.
 */
function estadosDePartes(estado: number, partes: readonly ParteLocal[], progresos: readonly number[]): (EstadoLocal | null)[] {
  return partes.map((p, i) => {
    const entera = p.episodios !== null && progresos[i]! >= p.episodios;
    if (estado === 3) return i === 0 || entera || p.ultimoVisto ? 3 : null;
    if (entera && i < partes.length - 1) return 3;
    return i === 0 || progresos[i]! > 0 ? (estado as EstadoLocal) : null;
  });
}

/** Una entrada de AniList sin nada visto: apuntada para después, o con otro estado pero en el episodio 0. */
const sinEmpezar = (r: RemotoSync) => r.estado === 2 || (r.progreso === 0 && r.estado !== 3);

/** Episodios vistos de una parte que demuestran que las anteriores también se vieron. */
const EPISODIOS_PARA_SEGUIDA = 2;

/** Una serie que animeav1 junta: un solo estado local y una entrada de AniList por parte. */
function planificarConPartes(l: LocalSync, partes: readonly ParteLocal[], remoto: ReadonlyMap<number, RemotoSync>, plan: Plan): void {
  const rs = partes.map((p) => remoto.get(p.anilistId) ?? null);
  const tope = (p: ParteLocal) => Math.min(p.episodios ?? MAX_PROGRESO, MAX_PROGRESO);
  const progresos = partes.map((p, i) =>
    rs[i]?.estado === 3 && p.episodios !== null ? tope(p) : Math.min(Math.max(p.progreso, rs[i]?.progreso ?? 0), tope(p)),
  );
  const hora = Math.max(0, ...rs.map((r) => r?.actualizado ?? 0));
  const combinado = estadoCombinado(rs);

  let estado = l.estado;
  let ganaLocal = false;
  if (estado === null) {
    if (combinado === null) return; // sin estado en ningún lado no se crea nada
    estado = combinado;
  } else if (combinado !== null && combinado !== estado) {
    // Que falte una parte, o que esté sin empezar, no es un cambio hecho en AniList.
    const esperados = estadosDePartes(estado, partes, progresos);
    const compatible = rs.every((r, i) => r === null || r.estado === esperados[i] || (esperados[i] === null && sinEmpezar(r)));
    if (!compatible) {
      plan.conflictos++;
      if (l.actualizado > hora) ganaLocal = true;
      else estado = combinado;
    }
  }

  // Nadie sigue una parte sin ver las de antes: una en Considerando, o en Viendo sin ningún episodio, se vio entera y se
  // quedó sin marcar. Un solo episodio de la siguiente aún no lo demuestra: mientras tanto, Considerando no se toca.
  const enEspera = new Set<number>();
  if (estado !== 2) {
    partes.forEach((p, i) => {
      const r = rs[i] ?? null;
      // También la que esta misma sincronización crearía, o pondría en Viendo, sin ningún episodio.
      const enViendo = r === null ? i === 0 : r.estado === 1 || (ganaLocal && estado === 1);
      const sinMarcar = r?.estado === 2 || (enViendo && progresos[i] === 0);
      if (!sinMarcar || p.episodios === null) return;
      const seguida = partes.some((q, j) => j > i && (rs[j]?.estado === 3 || progresos[j]! >= Math.min(EPISODIOS_PARA_SEGUIDA, tope(q))));
      if (seguida) progresos[i] = tope(p);
      else if (r?.estado === 2 && estado !== 3 && progresos[i] === 0 && progresos.some((n, j) => j > i && n > 0)) enEspera.add(i);
    });
  }

  // Completado aquí después de lo último que dice AniList: una parte que allí está empezada también se acabó.
  const estados = estadosDePartes(estado, partes, progresos).map((e, i) =>
    ganaLocal && estado === 3 && (rs[i]?.progreso ?? 0) > 0 ? 3 : e,
  );
  partes.forEach((p, i) => {
    if (estados[i] === 3 && p.episodios !== null) progresos[i] = tope(p);
  });

  const bajar: Bajada = { aid: l.aid };
  if (estado !== l.estado) {
    bajar.estado = estado as EstadoLocal;
    bajar.estadoEn = hora;
  }
  const tramos = partes.flatMap((p, i) => (progresos[i]! > p.progreso ? [{ desde: p.desde, progreso: progresos[i]! }] : []));
  if (tramos.length > 0) bajar.tramos = tramos;
  if (bajar.estado !== undefined || bajar.tramos !== undefined) plan.bajar.push(bajar);

  partes.forEach((p, i) => {
    const r = rs[i] ?? null;
    const e = estados[i] ?? null;
    if (e === null || enEspera.has(i)) return;
    const subir: Subida = { anilistId: p.anilistId };
    // Al avanzar, una parte pasa de sin empezar a empezada y de Viendo a Completada; lo demás solo si ganó lo local.
    const avanza = r !== null && ((r.estado === 2 && e !== 2) || (r.estado === 1 && e === 3) || (i > 0 && sinEmpezar(r)));
    if (e !== r?.estado && (r === null || avanza || ganaLocal)) subir.estado = e;
    if (progresos[i]! > (r?.progreso ?? 0)) subir.progreso = progresos[i]!;
    if (subir.estado !== undefined || subir.progreso !== undefined) plan.subir.push(subir);
  });
}
