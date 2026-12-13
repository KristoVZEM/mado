import { Desafio, FuenteCambio, SinConexion, SinRed, SinServidor } from '../../../core/src/errors.ts';

/**
 * Por qué la fuente (animeav1) no se puede usar ahora: no responde, no responde ella pero el resto de internet sí (un
 * bloqueo del proveedor), Cloudflare pide un desafío, o su formato cambió y esta versión de la app ya no lo entiende.
 */
export type CausaFuente = 'red' | 'bloqueo' | 'desafio' | 'cambio';

/**
 * `null` si el error no es un bloqueo de la fuente (un cambio de formato no lo es: ese se cuenta con `registrarFallo`).
 * Nunca devuelve `bloqueo`: para eso hace falta comprobar que el resto de internet responde (`puedeSerBloqueo`).
 */
export function causaDeFalloDeFuente(e: unknown): 'red' | 'desafio' | null {
  if (e instanceof Desafio) return 'desafio';
  if (e instanceof SinRed) return 'red';
  return null;
}

/**
 * La fuente no llegó a contestar (tiempo agotado o conexión cortada), no contestó mal. Si además el resto de internet
 * responde, lo probable es que el proveedor esté cortando el acceso a su dirección: en España pasa durante los partidos
 * de fútbol, cuando se bloquean direcciones de Cloudflare que comparten muchas webs. Un 5xx no cuenta: ahí el servidor
 * respondió.
 */
export function puedeSerBloqueo(e: unknown): boolean {
  return e instanceof SinConexion;
}

/** Con el bloqueo ya detectado, otro fallo de conexión no lo rebaja a «no responde» (ni hace falta comprobarlo otra vez). */
export function sigueBloqueada(actual: CausaFuente | null, e: unknown): boolean {
  return actual === 'bloqueo' && puedeSerBloqueo(e);
}

/**
 * El error dice que la respuesta ya no tiene la forma esperada. Un `SinServidor` solo cuenta si todos sus servidores
 * fallaron así (Zilla roto, por ejemplo); si alguno falló por red, no se sabe si la fuente cambió.
 */
export function esCambioDeFormato(e: unknown): boolean {
  if (e instanceof FuenteCambio) return true;
  return e instanceof SinServidor && e.causas.length > 0 && e.causas.every((c) => c instanceof FuenteCambio);
}

/** Cuántas series (o listas generales) distintas tienen que fallar por formato, seguidas, para avisar del cambio. */
export const SERIES_PARA_AVISO_CAMBIO = 3;

/**
 * Anota un fallo de la fuente. `clave` dice qué se pidió (el `slug` de la serie, `busqueda` o `catalogo`); sin clave no
 * se cuenta. Un fallo de formato suma su clave si es nueva, y con `SERIES_PARA_AVISO_CAMBIO` distintas la causa pasa a
 * `cambio`: una sola serie rota (borrada de la web, por ejemplo) nunca basta. Red y desafío salen al momento y no tocan
 * la cuenta. `causa` es `null` cuando no hay que cambiar el aviso. La cuenta se vacía con cualquier acierto de la fuente.
 */
export function registrarFallo(
  claves: readonly string[],
  e: unknown,
  clave?: string,
): { causa: CausaFuente | null; claves: readonly string[] } {
  const bloqueo = causaDeFalloDeFuente(e);
  if (bloqueo) return { causa: bloqueo, claves };
  if (clave === undefined || !esCambioDeFormato(e)) return { causa: null, claves };
  const nuevas = claves.includes(clave) ? claves : [...claves, clave];
  return { causa: nuevas.length >= SERIES_PARA_AVISO_CAMBIO ? 'cambio' : null, claves: nuevas };
}

const LOCAL = 'Biblioteca, Historial y Emisión siguen funcionando.';

/** Texto del aviso que se ve en toda la app mientras la fuente no se puede usar. */
export function textoAvisoFuente(causa: CausaFuente): string {
  // Corto a propósito: el botón «Buscar versión nueva» ya dice qué hacer.
  if (causa === 'cambio') return 'La fuente cambió y esta versión de Mado ya no la entiende.';
  if (causa === 'bloqueo') {
    return (
      'Tu proveedor de internet parece estar bloqueando la fuente: el resto de internet sí responde. ' +
      `En España pasa durante los partidos de fútbol y se levanta al terminar. ${LOCAL}`
    );
  }
  return causa === 'desafio'
    ? `La fuente está pidiendo un desafío de Cloudflare. ${LOCAL} Prueba a cambiar de red y reintenta.`
    : `La fuente no responde ahora. ${LOCAL} Revisa la conexión o prueba con otra red.`;
}
