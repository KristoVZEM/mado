import { agendaSemana } from '../../../core/src/index.ts';
import { clienteAnilist } from './anilistCliente.ts';
import { entradasDe } from './biblioteca.ts';
import { catalogoDeEmision, comprobarAgenda } from './comprobarAgenda.ts';
import {
  emisionEntre,
  estadoDatos,
  fuenteObraGuardar,
  guardarAjuste,
  guardarEmision,
  leerAjuste,
  listarBiblioteca,
  type EntradaEmision,
  type SerieFuente,
} from './datos.ts';
import { conResolucion, debeRefrescarAgenda, diasDeSemana, inicioDeSemana, type DiaAgenda } from './emision.ts';
import { textoDeError } from './errores.ts';
import { fuentesFondo } from './fuentes.ts';
import { conLimite } from './limite.ts';
import { depsResolver } from './resolverObraApp.ts';

/** Páginas de 50 que se piden como máximo a AniList para una semana (600 emisiones). */
const MAX_PAGINAS = 12;
const CLAVE_CARGA = 'anilist_agenda_cargada';
/** AniList puede esperar minutos tras un 429, y hasta que responda lo no comprobado sigue oculto. */
const LIMITE_AGENDA_MS = 60_000;

const vacia = () => ({
  entradas: [] as EntradaEmision[],
  /** Último episodio visto de cada serie de la biblioteca, para marcar lo que ya salió y no se ha visto. */
  ultimos: new Map<number, number | null>(),
  cargando: true,
  /** Aún no se sabe si toca actualizar la agenda: un día sin nada visible no se da todavía por vacío. */
  preparando: true,
  actualizando: false,
  comprobando: false,
  /** La última comprobación dejó obras sin mirar (sin red, desafío o algún fallo). */
  incompleta: false,
  avisoDatos: '',
  avisoRed: '',
});

/**
 * La agenda de la semana. Vive fuera de la pantalla de Emisión: se prepara al abrir Mado y la comprobación de qué hay en
 * animeav1 sigue aunque se cambie de pantalla.
 */
export const agenda = $state(vacia());

let inicioS = 0;
/** Sube al empezar de cero (otra semana): lo que siguiera en marcha para y no toca nada. */
let turno = 0;
let enCurso: Promise<void> | null = null;
let ultimaLectura = 0;
/** Día que se está viendo: sus obras se comprueban antes. Sin pantalla abierta, hoy. */
let diaALaVista: DiaAgenda | null = null;
/** Cómo se sigue cada serie, para las que se encuentran en animeav1 durante la sesión. */
let estados = new Map<number, number | null>();
/** Lo comprobado en esta sesión: una lectura de la base que empezó antes de guardarlo no lo trae. */
const resueltas = new Map<number, { serie: SerieFuente | null; en: number }>();

export function verDia(dia: DiaAgenda): void {
  diaALaVista = dia;
}

export function dejarDeVer(): void {
  diaALaVista = null;
}

/** Vuelve al estado inicial. */
export function reiniciarAgenda(): void {
  turno++;
  enCurso = null;
  diaALaVista = null;
  estados = new Map();
  resueltas.clear();
  Object.assign(agenda, vacia());
}

const estadoDe = (serie: SerieFuente | null) => (serie ? (estados.get(serie.aid) ?? null) : null);

/** Lee de la base la agenda y la biblioteca, las enseña y devuelve las entradas. Lanza si la agenda no se puede leer. */
async function leer(): Promise<EntradaEmision[]> {
  const lectura = ++ultimaLectura;
  const mio = turno;
  const [crudas, biblioteca] = await Promise.all([
    emisionEntre(inicioS, diasDeSemana(inicioS)[6]!.hastaS),
    listarBiblioteca().catch((e) => {
      console.error(e);
      return null;
    }),
  ]);
  if (mio !== turno) return crudas;
  if (biblioteca) {
    const mias = entradasDe(biblioteca, 'todos');
    estados = new Map(mias.map((x) => [x.aid, x.estado]));
    agenda.ultimos = new Map(mias.map((x) => [x.aid, x.ultimoEpisodio]));
  }
  let entradas = crudas;
  for (const e of crudas) {
    const r = resueltas.get(e.anilistId);
    if (r && !e.vinculada && (e.comprobadoEn ?? 0) < r.en) entradas = conResolucion(entradas, e.anilistId, r.serie, r.en, estadoDe(r.serie));
  }
  if (lectura === ultimaLectura) agenda.entradas = entradas;
  return entradas;
}

/** Busca en animeav1 lo que falta por comprobar; cada serie aparece en cuanto se encuentra. */
async function comprobar(entradas: EntradaEmision[], vigente: () => boolean): Promise<void> {
  agenda.comprobando = true;
  try {
    const dias = diasDeSemana(inicioS);
    const fin = await comprobarAgenda(
      entradas,
      () => {
        const ahoraS = Date.now() / 1000;
        return diaALaVista ?? dias.find((d) => ahoraS < d.hastaS) ?? dias[0]!;
      },
      {
        catalogoEmision: () => catalogoDeEmision((n) => fuentesFondo.catalogo({ estado: 'emision', pagina: n })),
        resolver: (previos) => depsResolver('baja', previos),
        guardar: fuenteObraGuardar,
        alResolver: (id, serie) => {
          const en = Date.now();
          resueltas.set(id, { serie, en });
          agenda.entradas = conResolucion(agenda.entradas, id, serie, en, estadoDe(serie));
        },
        cancelado: () => !vigente(),
        ahoraMs: () => Date.now(),
      },
    );
    if (vigente()) agenda.incompleta = fin === 'incompleta';
  } finally {
    if (vigente()) agenda.comprobando = false;
  }
}

async function cargar(): Promise<void> {
  const mio = turno;
  const vigente = () => mio === turno;
  agenda.preparando = true;
  agenda.incompleta = false;
  agenda.avisoRed = '';
  let aviso: string;
  try {
    aviso = (await estadoDatos()) ?? '';
  } catch (e) {
    aviso = textoDeError(e);
  }
  if (!vigente()) return;
  agenda.avisoDatos = aviso;
  if (aviso) {
    agenda.cargando = false;
    return;
  }
  // Primero lo que ya hay guardado, para no esperar a la red.
  let entradas = await leer().catch((e) => {
    console.error(e);
    return agenda.entradas;
  });
  if (!vigente()) return;
  agenda.cargando = false;

  const ultima = Number(await leerAjuste(CLAVE_CARGA).catch(() => null));
  if (!vigente()) return;
  if (debeRefrescarAgenda(Number.isFinite(ultima) && ultima > 0 ? ultima : null, Date.now())) {
    agenda.actualizando = true;
    agenda.preparando = false;
    try {
      const desde = inicioS;
      const hasta = diasDeSemana(desde)[6]!.hastaS;
      // El límite envuelve solo la petición: una respuesta tardía se descarta y no llega a guardarse.
      const { medias, items } = await conLimite(agendaSemana(clienteAnilist, desde, hasta, MAX_PAGINAS), LIMITE_AGENDA_MS);
      if (!vigente()) return;
      await guardarEmision(desde, hasta, medias, items);
      // Primero se muestra lo guardado; anotar la hora de la carga es secundario y no debe dejar la lista vacía.
      entradas = await leer();
      await guardarAjuste(CLAVE_CARGA, String(Date.now())).catch((e) => console.error(e));
    } catch (e) {
      console.error(e);
      if (vigente()) agenda.avisoRed = 'No se pudo actualizar la agenda; se muestra la última guardada.';
    } finally {
      if (vigente()) agenda.actualizando = false;
    }
  }
  if (!vigente()) return;
  agenda.preparando = false;
  await comprobar(entradas, vigente);
}

/**
 * Prepara la agenda de esta semana: enseña lo guardado, la actualiza si tiene más de 3 horas y comprueba qué hay en
 * animeav1. Si ya se está preparando se une a eso y solo vuelve a leer la base, por si cambió la biblioteca. Nunca lanza.
 */
export function prepararAgenda(): Promise<void> {
  const inicio = inicioDeSemana(Date.now());
  if (inicio !== inicioS) {
    reiniciarAgenda();
    inicioS = inicio;
  }
  if (enCurso) {
    if (!agenda.cargando && !agenda.avisoDatos) void leer().catch((e) => console.error(e));
    return enCurso;
  }
  const esta: Promise<void> = cargar()
    .catch((e) => console.error('agenda:', e))
    .finally(() => {
      if (enCurso === esta) enCurso = null;
    });
  enCurso = esta;
  return esta;
}
