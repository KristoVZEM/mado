import { Desafio, FuenteCambio, SinConexion, SinRed } from './errors.ts';

export const BASE = 'https://animeav1.com';
export const UA =
  'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36';

export interface Http {
  userAgent: string;
  get(url: string, init?: RequestInit): Promise<Response>;
}

export interface HttpOptions {
  /** En producción, el `fetch` de plugin-http; en tests, uno falso. */
  fetch?: typeof fetch;
  sleep?: (ms: number) => Promise<void>;
  now?: () => number;
  /** Pausa mínima entre el inicio de dos peticiones al mismo servidor. */
  gapMs?: number;
  /** Espera máxima de una petición. Con una función se consulta en cada petición (para poder cambiarla en marcha). */
  timeoutMs?: number | (() => number);
  retries?: number;
  /** Espera antes del reintento n: backoffMs * 2^n. */
  backoffMs?: number;
  /**
   * Cada intento que falla por red (también los que aún se van a reintentar), con la prioridad de la petición. Sirve
   * para reaccionar antes de que se agoten los reintentos: por ejemplo, sospechar un bloqueo con el primer fallo de
   * conexión. No debe lanzar; si lanza, se ignora.
   */
  alFallarIntento?: (e: SinRed, prioridad: Prioridad) => void;
}

/** El servidor de una URL, para llevar una cola por cada uno. */
function servidorDe(url: string): string {
  try {
    return new URL(url).host;
  } catch {
    return '';
  }
}

/** Quita el query y el fragmento: una URL de vídeo puede llevar un token en el query que no debe llegar a los mensajes. */
function sinQuery(url: string): string {
  try {
    const u = new URL(url);
    return u.origin + u.pathname;
  } catch {
    return 'la URL';
  }
}

export function assertNoChallenge(res: Response): void {
  const mitigated = res.headers.get('cf-mitigated') === 'challenge';
  // Cloudflare pone `server: cloudflare` en toda respuesta que pasa por su proxy, así que un
  // 503 con esa cabecera no distingue un desafío de una caída del origen. Es desafío si trae
  // `cf-mitigated: challenge` o si es un 403 servido por Cloudflare; un 503 lo trata `get` como 5xx.
  const cloudflare = /cloudflare/i.test(res.headers.get('server') ?? '');
  if (mitigated || (res.status === 403 && cloudflare)) {
    throw new Desafio(`Cloudflare pide un desafío (HTTP ${res.status}) en ${res.url ? sinQuery(res.url) : 'la fuente'}`);
  }
}

/** Lee el JSON de una respuesta de la fuente; si no es 2xx o no es JSON, la fuente cambió. */
export async function leerJson(res: Response, contexto: string): Promise<any> {
  if (!res.ok) throw new FuenteCambio(`${contexto}: HTTP ${res.status}`);
  let texto: string;
  try {
    texto = await res.text();
  } catch (e) {
    throw new SinRed(`${contexto}: se cortó la lectura de la respuesta`, { cause: e });
  }
  try {
    return JSON.parse(texto);
  } catch {
    throw new FuenteCambio(`${contexto}: la respuesta no es JSON`);
  }
}

/** `alta`: lo que el usuario acaba de pedir (abrir una serie, reproducir). `baja`: tareas de fondo que pueden esperar. */
export type Prioridad = 'alta' | 'baja';

/** El cliente principal (prioridad `alta`) y la forma de sacar vistas de otra prioridad que comparten su cola. */
export interface HttpConPrioridad extends Http {
  conPrioridad(prioridad: Prioridad): Http;
}

export function createHttp(opts: HttpOptions = {}): HttpConPrioridad {
  const doFetch = opts.fetch ?? fetch;
  const sleep = opts.sleep ?? ((ms: number) => new Promise<void>((r) => setTimeout(r, ms)));
  const now = opts.now ?? Date.now;
  const gapMs = opts.gapMs ?? 1500;
  const timeoutMs = () => (typeof opts.timeoutMs === 'function' ? opts.timeoutMs() : (opts.timeoutMs ?? 15_000));
  const retries = opts.retries ?? 2;
  const backoffMs = opts.backoffMs ?? 500;

  // Una cola de turnos por servidor (la pausa es cortesía con cada uno: pedir el vídeo a otro no tiene por qué esperar a la
  // web), con dos prioridades: aunque lleguen peticiones a la vez, cada una espera su turno y arranca al menos
  // gapMs después de la anterior. El siguiente se elige DESPUÉS de esperar la pausa: una petición `alta` (lo que hace el
  // usuario) que llega mientras se espera por una `baja` (tareas de fondo) pasa por delante, y espera como mucho el resto
  // de la pausa, no toda la cola.
  interface Cola {
    ultimo: number;
    pendientes: Record<Prioridad, Array<() => void>>;
    bombeando: boolean;
  }
  const colas = new Map<string, Cola>();
  async function bombear(cola: Cola): Promise<void> {
    if (cola.bombeando) return;
    cola.bombeando = true;
    const { pendientes } = cola;
    try {
      while (pendientes.alta.length + pendientes.baja.length > 0) {
        const espera = cola.ultimo + gapMs - now();
        if (espera > 0) await sleep(espera);
        const siguiente = pendientes.alta.shift() ?? pendientes.baja.shift();
        if (!siguiente) continue;
        cola.ultimo = now();
        siguiente();
      }
    } finally {
      cola.bombeando = false;
    }
  }
  function turno(url: string, prioridad: Prioridad): Promise<void> {
    const servidor = servidorDe(url);
    let cola = colas.get(servidor);
    if (!cola) {
      cola = { ultimo: -Infinity, pendientes: { alta: [], baja: [] }, bombeando: false };
      colas.set(servidor, cola);
    }
    const suya = cola;
    return new Promise<void>((resolver) => {
      suya.pendientes[prioridad].push(resolver);
      void bombear(suya);
    });
  }

  async function pedir(url: string, init: RequestInit, prioridad: Prioridad): Promise<Response> {
    for (let intento = 0; ; intento++) {
      await turno(url, prioridad);
      try {
        const res = await doFetch(url, {
          ...init,
          headers: { 'user-agent': UA, ...(init.headers as Record<string, string> | undefined) },
          signal: AbortSignal.timeout(timeoutMs()),
        });
        assertNoChallenge(res);
        if (res.status >= 500) {
          await res.body?.cancel().catch(() => {});
          throw new SinRed(`HTTP ${res.status} en ${sinQuery(url)}`);
        }
        return res;
      } catch (e) {
        if (e instanceof Desafio) throw e;
        const err =
          e instanceof SinRed
            ? e
            : new SinConexion(`sin respuesta de ${sinQuery(url)}: ${e instanceof Error ? e.message : String(e)}`, { cause: e });
        try {
          opts.alFallarIntento?.(err, prioridad);
        } catch {
          // Quien escucha no puede romper la petición.
        }
        if (intento >= retries) throw err;
        await sleep(backoffMs * 2 ** intento);
      }
    }
  }

  /** Una vista del mismo cliente con otra prioridad: comparte la cola y la pausa. */
  const vista = (prioridad: Prioridad): Http => ({
    userAgent: UA,
    get: (url, init) => pedir(url, init ?? {}, prioridad),
  });

  return { userAgent: UA, get: (url, init) => pedir(url, init ?? {}, 'alta'), conPrioridad: vista };
}
