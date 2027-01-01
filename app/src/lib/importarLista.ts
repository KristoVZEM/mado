import { Desafio, SinConexion } from '../../../core/src/errors.ts';
import {
  planificar, type Bajada, type EntradaLista, type EstadoLocal, type LocalSync, type MediaAnilist, type Parte,
} from '../../../core/src/index.ts';
import type { Importacion, MotivoDescarte, ResultadoImportar } from './datos.ts';
import { resolverParaImportar, type DepsResolverImportar } from './resolverParaImportar.ts';

export interface AvanceImportacion {
  total: number;
  hechas: number;
  anadidas: number;
  noAnadidas: number;
}

/** `incompleta`: algo se quedó sin buscar. La pasada siguiente sigue con ello. */
export type ResumenImportacion = AvanceImportacion & { fin: 'completa' | 'incompleta' | 'cancelada' };

export interface DepsImportarLista extends Pick<DepsResolverImportar, 'buscar' | 'ficha' | 'obra'> {
  /** De estas obras, las que hay que buscar. */
  pendientes(ids: number[]): Promise<number[]>;
  obrasPorMal(malIds: number[]): Promise<Map<number, MediaAnilist[]>>;
  importar(i: Importacion): Promise<ResultadoImportar>;
  descartar(anilistId: number, titulo: string, motivo: MotivoDescarte): Promise<void>;
  /** Las pantallas abiertas vuelven a leer la base. */
  refrescar(): void;
  alAvanzar(a: AvanceImportacion): void;
  cancelado(): boolean;
  ahoraMs(): number;
}

/** Viendo, Pausado, Considerando, Completado y Dropeado. */
const ORDEN: Record<EstadoLocal, number> = { 1: 0, 5: 1, 2: 2, 3: 3, 4: 4 };
const POR_LOTE = 10;
const MAX_FALLOS_SEGUIDOS = 3;
const ENTRE_REFRESCOS_MS = 5000;

const nombre = (e: unknown) => (e instanceof Error ? e.name : typeof e);

/**
 * Lo que AniList dice de una serie que aún no está aquí. Lo calcula el motor de sincronización, para que la sincronización
 * siguiente no encuentre diferencias. `null` si esa sincronización crearía en AniList una obra que el usuario no tiene en su
 * lista (pasa si falta la primera parte).
 */
export function bajadaInicial(
  aid: number,
  medias: readonly MediaAnilist[],
  partes: readonly Parte[],
  lista: ReadonlyMap<number, EntradaLista>,
): Bajada | null {
  const primera = medias[0]!;
  const ultima = partes.at(-1);
  const local: LocalSync = {
    aid,
    anilistId: primera.anilistId,
    estado: null,
    actualizado: 0,
    progreso: 0,
    episodios: ultima ? (ultima.hasta === null ? null : ultima.hasta - partes[0]!.desde + 1) : primera.episodios,
  };
  if (ultima) {
    local.partes = partes.map((p) => ({
      anilistId: p.anilistId,
      desde: p.desde,
      progreso: 0,
      episodios: p.hasta === null ? null : p.hasta - p.desde + 1,
      ultimoVisto: false,
    }));
  }
  const remotos = medias.flatMap((m) => lista.get(m.anilistId) ?? []);
  const plan = planificar([local], remotos);
  if (plan.subir.some((s) => !lista.has(s.anilistId))) return null;
  return plan.bajar[0] ?? null;
}

/**
 * Busca en la fuente las series de la lista de AniList que no están en este equipo y las añade, de una en una. Cada resultado
 * se guarda al momento, así que una pasada cortada sigue después donde quedó. Un fallo de red no se anota: no significa que no
 * esté. Sin conexión o con un desafío se para; otro fallo salta esa obra, y con tres seguidos se para. Nunca escribe en
 * AniList. Solo lanza si falla la base al empezar.
 */
export async function importarLista(lista: readonly EntradaLista[], deps: DepsImportarLista): Promise<ResumenImportacion> {
  const buscables = lista.filter((e) => !e.adulto);
  const faltan = new Set(await deps.pendientes(buscables.map((e) => e.anilistId)));
  const entradas = buscables.filter((e) => faltan.has(e.anilistId)).sort((a, b) => ORDEN[a.estado] - ORDEN[b.estado]);
  const porId = new Map(lista.map((e) => [e.anilistId, e]));
  const avance: AvanceImportacion = { total: entradas.length, hechas: 0, anadidas: 0, noAnadidas: 0 };

  const porMal = new Map<number, MediaAnilist[]>();
  const obrasDeMal = async (malId: number): Promise<MediaAnilist[]> => {
    if (!porMal.has(malId)) porMal.set(malId, (await deps.obrasPorMal([malId])).get(malId) ?? []);
    return porMal.get(malId)!;
  };
  /** Obras que llegaron como parte de una serie ya añadida. */
  const resueltas = new Set<number>();
  let fallosSeguidos = 0;
  let incompleta = false;
  let ultimoRefresco = -Infinity;
  let sinRefrescar = false;

  /** Anota un fallo. Devuelve si hay que seguir. */
  const seguirTras = (e: unknown): boolean => {
    console.error('importar lista', nombre(e));
    incompleta = true;
    return !(e instanceof SinConexion || e instanceof Desafio) && ++fallosSeguidos < MAX_FALLOS_SEGUIDOS;
  };

  const descartar = async (id: number, titulo: string, motivo: MotivoDescarte) => {
    await deps.descartar(id, titulo, motivo);
    if (motivo !== 'quitada') avance.noAnadidas++;
  };

  const traer = async (e: EntradaLista): Promise<void> => {
    const deMal = e.malId === null ? [] : await obrasDeMal(e.malId);
    const obra = deMal.find((m) => m.anilistId === e.anilistId) ?? (await deps.obra(e.anilistId));
    if (!obra) return descartar(e.anilistId, e.titulo ?? `AniList ${e.anilistId}`, 'sin_confirmar');
    const r = await resolverParaImportar(obra, { buscar: deps.buscar, ficha: deps.ficha, obra: deps.obra, obrasDeMal });
    if (r.tipo === 'no') return descartar(e.anilistId, obra.tituloRomaji, r.motivo);
    const bajada = bajadaInicial(r.serie.aid, r.medias, r.partes, porId);
    if (!bajada) return descartar(e.anilistId, obra.tituloRomaji, 'otra_parte');
    const res = await deps.importar({ ...r.serie, confianza: r.confianza, medias: r.medias, partes: r.partes, bajada });
    if (res === 'quitada' || res === 'otra_parte') return descartar(e.anilistId, obra.tituloRomaji, res);
    for (const m of r.medias) resueltas.add(m.anilistId);
    if (res === 'anadida') avance.anadidas++;
    const ahora = deps.ahoraMs();
    sinRefrescar = ahora - ultimoRefresco < ENTRE_REFRESCOS_MS;
    if (!sinRefrescar) {
      ultimoRefresco = ahora;
      deps.refrescar();
    }
  };

  const recorrer = async (): Promise<ResumenImportacion['fin']> => {
    for (let i = 0; i < entradas.length; i += POR_LOTE) {
      const lote = entradas.slice(i, i + POR_LOTE);
      if (deps.cancelado()) return 'cancelada';
      const malIds = [...new Set(lote.flatMap((e) => (e.malId === null || resueltas.has(e.anilistId) ? [] : [e.malId])))];
      try {
        const nuevos = malIds.filter((m) => !porMal.has(m));
        if (nuevos.length > 0) for (const [m, obras] of await deps.obrasPorMal(nuevos)) porMal.set(m, obras);
      } catch (e) {
        if (!seguirTras(e)) return 'incompleta';
        continue;
      }
      for (const e of lote) {
        if (deps.cancelado()) return 'cancelada';
        try {
          if (!resueltas.has(e.anilistId)) await traer(e);
        } catch (err) {
          if (!seguirTras(err)) return 'incompleta';
          continue;
        }
        fallosSeguidos = 0;
        avance.hechas++;
        deps.alAvanzar({ ...avance });
      }
    }
    return incompleta ? 'incompleta' : 'completa';
  };

  const fin = await recorrer();
  if (sinRefrescar) deps.refrescar();
  return { ...avance, fin };
}
