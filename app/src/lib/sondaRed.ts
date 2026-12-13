/** A dónde se pregunta: AniList ya está entre los hosts permitidos y no comparte dirección con la fuente. */
export const URL_SONDA = 'https://graphql.anilist.co';

/** Espera máxima de la sonda: si internet funciona, AniList contesta mucho antes. */
export const ESPERA_SONDA_MS = 8_000;

export interface OpcionesSonda {
  /** En la app, el `fetch` de plugin-http; en las pruebas, uno falso. */
  fetch: typeof fetch;
  /** Turno del limitador de AniList: la sonda cuenta como una petición más. */
  esperarTurno?: () => Promise<void>;
  timeoutMs?: number;
}

/**
 * ¿Responde el resto de internet? Una consulta mínima a AniList (`{ __typename }`): basta con que llegue cualquier
 * respuesta HTTP, aunque sea un error, para saber que hay conexión. Nunca lanza: ante cualquier fallo devuelve `false`,
 * y el aviso se queda en «la fuente no responde», que es lo prudente.
 */
export async function respondeInternet(opciones: OpcionesSonda): Promise<boolean> {
  try {
    await opciones.esperarTurno?.();
    const res = await opciones.fetch(URL_SONDA, {
      method: 'POST',
      headers: { 'content-type': 'application/json', accept: 'application/json' },
      body: JSON.stringify({ query: '{ __typename }' }),
      signal: AbortSignal.timeout(opciones.timeoutMs ?? ESPERA_SONDA_MS),
    });
    await res.body?.cancel().catch(() => {});
    return true;
  } catch {
    return false;
  }
}
