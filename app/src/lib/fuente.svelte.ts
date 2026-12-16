import { fetch as fetchDeTauri } from '@tauri-apps/plugin-http';
import { limitadorAnilist } from './anilistCliente.ts';
import { mensajeDeError } from './errores.ts';
import { causaDeFalloDeFuente, puedeSerBloqueo, registrarFallo, sigueBloqueada, type CausaFuente } from './fuente.ts';
import { fuentes } from './fuentes.ts';
import { respondeInternet } from './sondaRed.ts';

/** Estado de la fuente para el aviso global. `causa` es `null` mientras todo va bien. */
export const fuente = $state<{ causa: CausaFuente | null; descartado: boolean; probando: boolean }>({
  causa: null,
  descartado: false,
  probando: false,
});

/** Series (o `busqueda`/`catalogo`) que fallaron por formato desde el último acierto de la fuente. */
let fallosDeFormato: readonly string[] = [];

/** ¿Responde el resto de internet? Pasa por el limitador de AniList, que es a quien pregunta. */
const hayInternet = () =>
  respondeInternet({ fetch: fetchDeTauri as typeof fetch, esperarTurno: () => limitadorAnilist.esperar() });

/** Lo mismo para quien resuelve fuera de esta pantalla (las descargas): ¿el fallo es de la fuente o de la red? */
export const comprobarInternet = hayInternet;

const NOTA_BLOQUEO = 'fuente: no contesta pero AniList sí; probable bloqueo del proveedor de internet';

let sondeando = false;

/** Sube cada vez que la fuente contesta bien: una comprobación empezada antes ya no vale. */
let recuperaciones = 0;

/** Sin aviso, o con «no responde»: lo que el bloqueo puede sustituir. Un desafío o un cambio de formato mandan más. */
const puedePasarABloqueo = () => fuente.causa === null || fuente.causa === 'red';

/**
 * La fuente no llegó a contestar: si el resto de internet sí, el aviso pasa a «bloqueo del proveedor». Una sola
 * comprobación a la vez.
 */
async function comprobarBloqueo(): Promise<void> {
  if (sondeando) return;
  sondeando = true;
  const antes = recuperaciones;
  try {
    const conInternet = await hayInternet();
    // Mientras se preguntaba, la fuente pudo volver (y ya no hay nada que avisar) o fallar por otra cosa.
    if (conInternet && recuperaciones === antes && puedePasarABloqueo()) {
      fuente.causa = 'bloqueo';
      fuente.descartado = false;
      console.warn(NOTA_BLOQUEO);
    }
  } finally {
    sondeando = false;
  }
}

/**
 * Un intento de algo que pidió el usuario no llegó a conectar con la fuente, aunque la petición aún se reintente: se
 * pregunta ya a AniList, en paralelo con los reintentos, para avisar del bloqueo en segundos y no al agotarlos. Si la
 * fuente acaba contestando, la pantalla llama a `fuenteRecuperada` y el aviso se va.
 */
export function sospecharBloqueo(e: unknown): void {
  if (!puedeSerBloqueo(e) || !puedePasarABloqueo()) return;
  void comprobarBloqueo();
}

/**
 * Una pantalla encontró un error al pedir algo a la fuente. Red y desafío avisan al momento; un cambio de formato solo
 * cuando falla en varias series seguidas (`registrarFallo`). `clave` es lo que se pidió: el `slug` de la serie,
 * `busqueda` o `catalogo`. Otros errores se ignoran. Si la fuente no llegó a contestar, se mira después si el resto de
 * internet sí (`comprobarBloqueo`).
 */
export function avisarFalloDeFuente(e: unknown, clave?: string): void {
  if (sigueBloqueada(fuente.causa, e)) return;
  const r = registrarFallo(fallosDeFormato, e, clave);
  fallosDeFormato = r.claves;
  if (r.causa === null || r.causa === fuente.causa) return;
  fuente.causa = r.causa;
  // Una causa nueva se enseña aunque se cerrara el aviso de la anterior.
  fuente.descartado = false;
  if (r.causa === 'red' && puedeSerBloqueo(e)) void comprobarBloqueo();
}

/**
 * Mensaje de una pantalla para un fallo al pedir algo a la fuente: el de `mensajeDeError`, pero sin contradecir a la
 * tarjeta cuando ya se detectó un bloqueo del proveedor (con la comprobación en paralelo, casi siempre antes de que la
 * petición se rinda).
 */
export function mensajeDeFalloDeFuente(e: unknown): string {
  return mensajeDeError(e, fuente.causa);
}

/** Una petición a la fuente salió bien: el aviso se quita, la cuenta de fallos de formato vuelve a cero. */
export function fuenteRecuperada(): void {
  recuperaciones++;
  fuente.causa = null;
  fuente.descartado = false;
  fallosDeFormato = [];
}

/**
 * Botón «Reintentar»: una búsqueda corta. Si la fuente contesta (aunque sea con otro error), ya no está bloqueada. Si
 * sigue sin contestar, se vuelve a mirar el resto de internet: el aviso dice lo que pasa ahora, no lo de antes.
 */
export async function reintentarFuente(): Promise<void> {
  fuente.probando = true;
  try {
    await fuentes.buscar('one piece');
    fuenteRecuperada();
  } catch (e) {
    const causa = causaDeFalloDeFuente(e);
    if (!causa) fuenteRecuperada();
    else if (puedeSerBloqueo(e)) {
      const bloqueo = await hayInternet();
      if (bloqueo && fuente.causa !== 'bloqueo') console.warn(NOTA_BLOQUEO);
      fuente.causa = bloqueo ? 'bloqueo' : 'red';
    } else fuente.causa = causa;
  } finally {
    fuente.probando = false;
  }
}
