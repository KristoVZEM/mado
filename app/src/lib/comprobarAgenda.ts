import { Desafio, SinConexion } from '../../../core/src/errors.ts';
import type { ResultadoBusqueda } from '../../../core/src/index.ts';
import type { EntradaEmision, SerieFuente } from './datos.ts';
import { porComprobar } from './emision.ts';
import { aObraAResolver, porTituloExacto, resolverObra, type DepsResolver } from './resolverObra.ts';

/** Páginas de 20 que se piden como mucho del catálogo de emisión (medido el 2026-12-20: 3 páginas, 42 series). */
const MAX_PAGINAS_CATALOGO = 10;
const POR_PAGINA = 20;
/** Fallos seguidos (que no sean falta de conexión ni desafío) a partir de los cuales se deja de insistir. */
const MAX_FALLOS_SEGUIDOS = 3;

export interface DepsComprobar {
  catalogoEmision(): Promise<ResultadoBusqueda[]>;
  resolver(previos: readonly ResultadoBusqueda[]): DepsResolver;
  guardar(anilistId: number, serie: SerieFuente | null): Promise<void>;
  /** La pantalla la enseña (o la descarta) en cuanto se sabe. */
  alResolver(anilistId: number, serie: SerieFuente | null): void;
  cancelado(): boolean;
  ahoraMs(): number;
}

/** `incompleta`: algo se quedó sin comprobar (se paró o alguna obra falló). */
export type FinComprobacion = 'completa' | 'incompleta' | 'cancelada';

/** Todo el catálogo de emisión de animeav1: páginas hasta una incompleta o vacía, con tope. */
export async function catalogoDeEmision(
  pagina: (n: number) => Promise<ResultadoBusqueda[]>,
  maxPaginas = MAX_PAGINAS_CATALOGO,
): Promise<ResultadoBusqueda[]> {
  const todo: ResultadoBusqueda[] = [];
  for (let n = 1; n <= maxPaginas; n++) {
    const r = await pagina(n);
    todo.push(...r);
    if (r.length < POR_PAGINA) break;
  }
  return todo;
}

const nombre = (e: unknown) => (e instanceof Error ? e.name : typeof e);

/**
 * Comprueba en animeav1 las obras de la agenda sin vínculo ni comprobación vigente. Primero, todas las que están en el
 * catálogo de emisión, que no piden nada más; después el resto, de una en una, porque cada una son varias peticiones y casi
 * ninguna aparece. `primero` dice qué día va antes y se consulta en cada paso: el usuario puede cambiarlo.
 *
 * Cada resultado se guarda y se avisa al momento. Un fallo no se recuerda: no significa que animeav1 no la
 * tenga. Sin conexión (no llegó respuesta HTTP) o con desafío se para; otro fallo (p. ej. una serie que da 404 o 500)
 * salta esa obra, para que no bloquee a las que van detrás, y con `MAX_FALLOS_SEGUIDOS` seguidos se para. Nunca lanza.
 */
export async function comprobarAgenda(
  entradas: readonly EntradaEmision[],
  primero: () => { desdeS: number; hastaS: number },
  deps: DepsComprobar,
): Promise<FinComprobacion> {
  const pendientes = porComprobar(entradas, deps.ahoraMs(), primero());
  if (pendientes.length === 0) return 'completa';
  if (deps.cancelado()) return 'cancelada';
  const previos = await deps.catalogoEmision().catch((e) => {
    console.error('catálogo de emisión', nombre(e));
    return [] as ResultadoBusqueda[];
  });
  const resolver = deps.resolver(previos);
  let fin: FinComprobacion = 'completa';
  let fallosSeguidos = 0;

  /** Guarda y enseña un resultado. Devuelve si hay que seguir. */
  const anotar = async (e: EntradaEmision, serie: SerieFuente | null): Promise<boolean> => {
    await deps.guardar(e.anilistId, serie).catch((err) => console.error('fuente_obra', nombre(err)));
    if (deps.cancelado()) return false;
    deps.alResolver(e.anilistId, serie);
    return true;
  };

  let resto: EntradaEmision[] = [];
  for (const e of pendientes) {
    if (deps.cancelado()) return 'cancelada';
    const r = porTituloExacto(aObraAResolver(e), previos);
    if (!r) resto.push(e);
    else if (!(await anotar(e, { aid: r.aid, slug: r.slug, titulo: r.titulo }))) return 'cancelada';
  }

  while (resto.length > 0) {
    if (deps.cancelado()) return 'cancelada';
    const dia = primero();
    const e = resto.find((x) => x.emiteEn >= dia.desdeS && x.emiteEn < dia.hastaS) ?? resto[0]!;
    resto = resto.filter((x) => x !== e);
    let serie: SerieFuente | null;
    try {
      const r = await resolverObra(aObraAResolver(e), resolver);
      serie = r.tipo === 'serie' ? { aid: r.aid, slug: r.slug, titulo: r.titulo } : null;
    } catch (err) {
      console.error('comprobar agenda', nombre(err));
      if (err instanceof SinConexion || err instanceof Desafio || ++fallosSeguidos >= MAX_FALLOS_SEGUIDOS) return 'incompleta';
      fin = 'incompleta';
      continue;
    }
    fallosSeguidos = 0;
    if (!(await anotar(e, serie))) return 'cancelada';
  }
  return fin;
}
