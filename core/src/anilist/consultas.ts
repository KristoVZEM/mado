import type { CandidatoAnilist } from './emparejar.ts';
import type { ClienteAnilist } from './cliente.ts';
import type { MediaAnilist, RecomendacionAnilist, RelacionAnilist } from './tipos.ts';

const FRAGMENTO = `fragment CamposMedia on Media {
  id idMal isAdult
  title { romaji english native }
  synonyms seasonYear startDate { year }
  episodes duration status format description(asHtml: false) genres averageScore
  coverImage { large } bannerImage
  nextAiringEpisode { episode airingAt }
  studios(isMain: true) { nodes { name } }
  relations { edges { relationType node { id idMal type episodes title { romaji } coverImage { large } } } }
}`;

const TITULOS_POR_PETICION = 3;

const txt = (v: unknown): string | null => (typeof v === 'string' && v.trim() !== '' ? v.trim() : null);
const ent = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? Math.trunc(v) : null);
const https = (v: unknown): string | null => {
  const t = txt(v);
  return t !== null && t.startsWith('https://') ? t : null;
};

/** Normaliza una obra de la API. `null` si no sirve (sin id, sin título, o contenido adulto). */
export function parseMedia(raw: any): MediaAnilist | null {
  if (!raw || typeof raw !== 'object' || raw.isAdult === true) return null;
  const id = ent(raw.id);
  if (id === null || id <= 0) return null;
  const romaji = txt(raw.title?.romaji) ?? txt(raw.title?.english) ?? txt(raw.title?.native);
  if (romaji === null) return null;
  const relaciones: RelacionAnilist[] = (Array.isArray(raw.relations?.edges) ? raw.relations.edges : [])
    .filter((e: any) => e?.node?.type === 'ANIME' && ent(e.node.id) !== null)
    .map((e: any) => ({
      anilistId: ent(e.node.id)!,
      tipo: txt(e.relationType) ?? 'OTHER',
      titulo: txt(e.node.title?.romaji) ?? '',
      portada: https(e.node.coverImage?.large),
      malId: ent(e.node.idMal),
      episodios: ent(e.node.episodes),
    }));
  return {
    anilistId: id,
    malId: ent(raw.idMal),
    tituloRomaji: romaji,
    tituloIngles: txt(raw.title?.english),
    tituloNativo: txt(raw.title?.native),
    sinopsis: txt(raw.description),
    generos: (Array.isArray(raw.genres) ? raw.genres : []).map(txt).filter((g: string | null): g is string => g !== null),
    formato: txt(raw.format),
    estudio: txt(raw.studios?.nodes?.[0]?.name),
    puntuacion: ent(raw.averageScore),
    episodios: ent(raw.episodes),
    estado: txt(raw.status),
    portada: https(raw.coverImage?.large),
    banner: https(raw.bannerImage),
    siguienteEp: ent(raw.nextAiringEpisode?.episode),
    siguienteEn: ent(raw.nextAiringEpisode?.airingAt),
    relaciones,
    sinonimos: (Array.isArray(raw.synonyms) ? raw.synonyms : []).map(txt).filter((s: string | null): s is string => s !== null),
    anio: ent(raw.seasonYear) ?? ent(raw.startDate?.year),
    duracion: ent(raw.duration),
  };
}

/** Una consulta con `n` búsquedas por título, cada una con su alias `b0…` y su variable `$t0…`. */
export function consultaBuscar(n: number): string {
  const vars = Array.from({ length: n }, (_, i) => `$t${i}: String`).join(', ');
  const campos = Array.from(
    { length: n },
    (_, i) => `b${i}: Page(perPage: 5) { media(search: $t${i}, type: ANIME, sort: SEARCH_MATCH) { ...CamposMedia } }`,
  ).join('\n  ');
  return `query (${vars}) {\n  ${campos}\n}\n${FRAGMENTO}`;
}

const MAL_POR_PETICION = 10;

/** Una consulta con `n` búsquedas por id de MyAnimeList, cada una con su alias `m0…` y su variable `$m0…`. */
function consultaPorMal(n: number): string {
  const vars = Array.from({ length: n }, (_, i) => `$m${i}: Int`).join(', ');
  const campos = Array.from(
    { length: n },
    (_, i) => `m${i}: Page(perPage: 5) { media(idMal: $m${i}, type: ANIME) { ...CamposMedia } }`,
  ).join('\n  ');
  return `query (${vars}) {\n  ${campos}\n}\n${FRAGMENTO}`;
}

/**
 * Las obras de AniList de cada id de MyAnimeList (varias si AniList parte lo que MAL junta, como Steel Ball Run), ya
 * normalizadas: sin adultos ni inválidas. Un id sin obras queda con lista vacía. Agrupa varios ids por petición.
 */
export async function obrasPorMal(cliente: ClienteAnilist, malIds: readonly number[]): Promise<Map<number, MediaAnilist[]>> {
  const salida = new Map<number, MediaAnilist[]>();
  for (let i = 0; i < malIds.length; i += MAL_POR_PETICION) {
    const grupo = malIds.slice(i, i + MAL_POR_PETICION);
    const variables = Object.fromEntries(grupo.map((m, j) => [`m${j}`, m]));
    const data = await cliente.consultar<Record<string, any>>(consultaPorMal(grupo.length), variables);
    grupo.forEach((m, j) => {
      const lista = Array.isArray(data?.[`m${j}`]?.media) ? data[`m${j}`].media : [];
      salida.set(m, lista.map(parseMedia).filter((x: MediaAnilist | null): x is MediaAnilist => x !== null));
    });
  }
  return salida;
}

/** Candidatos para cada título, alineados con `titulos`. Agrupa varias búsquedas por petición. */
export async function buscarCandidatos(cliente: ClienteAnilist, titulos: readonly string[]): Promise<MediaAnilist[][]> {
  const salida: MediaAnilist[][] = [];
  for (let i = 0; i < titulos.length; i += TITULOS_POR_PETICION) {
    const grupo = titulos.slice(i, i + TITULOS_POR_PETICION);
    const variables = Object.fromEntries(grupo.map((t, j) => [`t${j}`, t]));
    const data = await cliente.consultar<Record<string, any>>(consultaBuscar(grupo.length), variables);
    grupo.forEach((_, j) => {
      const lista = Array.isArray(data?.[`b${j}`]?.media) ? data[`b${j}`].media : [];
      salida.push(lista.map(parseMedia).filter((m: MediaAnilist | null): m is MediaAnilist => m !== null));
    });
  }
  return salida;
}

const CONSULTA_AGENDA = `query ($desde: Int, $hasta: Int, $pagina: Int) {
  Page(page: $pagina, perPage: 50) {
    pageInfo { hasNextPage }
    airingSchedules(airingAt_greater: $desde, airingAt_lesser: $hasta, sort: TIME) {
      episode airingAt media { ...CamposMedia }
    }
  }
}
${FRAGMENTO}`;

export interface ItemAgenda {
  anilistId: number;
  episodio: number;
  /** Segundos desde 1970. */
  emiteEn: number;
}

/** La agenda de emisión entre `desdeS` y `hastaS` (segundos), con las obras sin repetir. */
export async function agendaSemana(
  cliente: ClienteAnilist,
  desdeS: number,
  hastaS: number,
  maxPaginas = 6,
): Promise<{ medias: MediaAnilist[]; items: ItemAgenda[] }> {
  const medias = new Map<number, MediaAnilist>();
  const items: ItemAgenda[] = [];
  for (let pagina = 1; pagina <= maxPaginas; pagina++) {
    const data = await cliente.consultar<any>(CONSULTA_AGENDA, { desde: desdeS, hasta: hastaS, pagina });
    for (const a of Array.isArray(data?.Page?.airingSchedules) ? data.Page.airingSchedules : []) {
      const media = parseMedia(a?.media);
      const episodio = ent(a?.episode);
      const emiteEn = ent(a?.airingAt);
      if (!media || episodio === null || episodio <= 0 || emiteEn === null) continue;
      if (!medias.has(media.anilistId)) medias.set(media.anilistId, media);
      items.push({ anilistId: media.anilistId, episodio, emiteEn });
    }
    if (data?.Page?.pageInfo?.hasNextPage !== true) break;
  }
  return { medias: [...medias.values()], items };
}

const CONSULTA_POPULARES = `query ($n: Int) {
  Page(page: 1, perPage: $n) {
    media(type: ANIME, status: RELEASING, sort: POPULARITY_DESC, isAdult: false) { ...CamposMedia }
  }
}
${FRAGMENTO}`;

/** Las `n` obras que se están emitiendo ahora, de más a menos populares en AniList. */
export async function popularesEnEmision(cliente: ClienteAnilist, n = 12): Promise<MediaAnilist[]> {
  const data = await cliente.consultar<any>(CONSULTA_POPULARES, { n });
  const lista = Array.isArray(data?.Page?.media) ? data.Page.media : [];
  return lista.map(parseMedia).filter((m: MediaAnilist | null): m is MediaAnilist => m !== null);
}

/** Los datos de una obra que necesita el emparejador. */
export function aCandidato(m: MediaAnilist): CandidatoAnilist {
  return {
    anilistId: m.anilistId,
    tituloRomaji: m.tituloRomaji,
    tituloIngles: m.tituloIngles,
    tituloNativo: m.tituloNativo,
    sinonimos: m.sinonimos,
    anio: m.anio,
    episodios: m.episodios,
  };
}

const CONSULTA_OBRA = `query ($id: Int) {
  Media(id: $id, type: ANIME) { ...CamposMedia }
}
${FRAGMENTO}`;

/**
 * Una obra por su id de AniList, normalizada. Devuelve `null` si la respuesta no trae una obra válida (adulta, sin
 * título). Lanza si AniList responde con error (p. ej. un id que no existe da 404): quien llama decide qué hacer.
 */
export async function obraPorId(cliente: ClienteAnilist, anilistId: number): Promise<MediaAnilist | null> {
  const data = await cliente.consultar<any>(CONSULTA_OBRA, { id: anilistId });
  return parseMedia(data?.Media);
}

const CONSULTA_RECOMENDACIONES = `query ($id: Int) {
  Media(id: $id, type: ANIME) {
    recommendations(sort: RATING_DESC, perPage: 10) {
      nodes { rating mediaRecommendation { id type isAdult title { romaji } coverImage { large } } }
    }
  }
}`;

/**
 * Lo que los usuarios de AniList recomiendan a partir de una obra, de más a menos votado. Solo anime, sin contenido
 * adulto y con id y título; lo demás se descarta sin fallar.
 */
export async function recomendaciones(cliente: ClienteAnilist, anilistId: number): Promise<RecomendacionAnilist[]> {
  const data = await cliente.consultar<any>(CONSULTA_RECOMENDACIONES, { id: anilistId });
  const nodos = data?.Media?.recommendations?.nodes;
  if (!Array.isArray(nodos)) return [];
  const salida: RecomendacionAnilist[] = [];
  for (const n of nodos) {
    const m = n?.mediaRecommendation;
    if (!m || m.isAdult === true || m.type !== 'ANIME') continue;
    const id = ent(m.id);
    const titulo = txt(m.title?.romaji);
    if (id === null || id <= 0 || titulo === null) continue;
    salida.push({ anilistId: id, titulo, portada: https(m.coverImage?.large), valoracion: ent(n.rating) ?? 0 });
  }
  return salida;
}
