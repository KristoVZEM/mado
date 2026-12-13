/**
 * Tope para establecer la conexión con la fuente (TCP y TLS), aparte de la espera total de la petición, que se elige en
 * Ajustes. Con la red bien, conectar con la fuente tarda mucho menos de un segundo, aunque luego la respuesta se haga
 * esperar. Cuando el proveedor bloquea su dirección, la conexión no llega a establecerse nunca: con este tope, cada
 * intento falla a los pocos segundos en vez de agotar la espera entera.
 */
export const TOPE_CONEXION_MS = 5_000;

/** Opción propia del `fetch` de plugin-http: tiempo máximo para conectar, en milisegundos. */
type ConTope = RequestInit & { connectTimeout?: number };

/** Envuelve un `fetch` de plugin-http para que toda petición lleve `connectTimeout`, salvo que ya traiga uno. */
export function conTopeDeConexion(
  fetchBase: (url: string | URL | Request, init?: ConTope) => Promise<Response>,
  topeMs: number = TOPE_CONEXION_MS,
): typeof fetch {
  return ((url: string | URL | Request, init?: ConTope) =>
    fetchBase(url, { ...init, connectTimeout: init?.connectTimeout ?? topeMs })) as typeof fetch;
}
