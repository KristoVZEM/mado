import { causaDeFalloDeFuente, registrarFallo, type CausaFuente } from './fuente.ts';
import { fuentes } from './fuentes.ts';

/** Estado de la fuente para el aviso global. `causa` es `null` mientras todo va bien. */
export const fuente = $state<{ causa: CausaFuente | null; descartado: boolean; probando: boolean }>({
  causa: null,
  descartado: false,
  probando: false,
});

/** Series (o `busqueda`/`catalogo`) que fallaron por formato desde el último acierto de la fuente. */
let fallosDeFormato: readonly string[] = [];

/**
 * Una pantalla encontró un error al pedir algo a la fuente. Red y desafío avisan al momento; un cambio de formato solo
 * cuando falla en varias series seguidas (`registrarFallo`). `clave` es lo que se pidió: el `slug` de la serie,
 * `busqueda` o `catalogo`. Otros errores se ignoran.
 */
export function avisarFalloDeFuente(e: unknown, clave?: string): void {
  const r = registrarFallo(fallosDeFormato, e, clave);
  fallosDeFormato = r.claves;
  if (r.causa === null || r.causa === fuente.causa) return;
  fuente.causa = r.causa;
  // Una causa nueva se enseña aunque se cerrara el aviso de la anterior.
  fuente.descartado = false;
}

/** Una petición a la fuente salió bien: el aviso se quita, la cuenta de fallos de formato vuelve a cero. */
export function fuenteRecuperada(): void {
  fuente.causa = null;
  fuente.descartado = false;
  fallosDeFormato = [];
}

/** Botón «Reintentar»: una búsqueda corta. Si la fuente contesta (aunque sea con otro error), ya no está bloqueada. */
export async function reintentarFuente(): Promise<void> {
  fuente.probando = true;
  try {
    await fuentes.buscar('one piece');
    fuenteRecuperada();
  } catch (e) {
    if (causaDeFalloDeFuente(e)) fuente.causa = causaDeFalloDeFuente(e);
    else fuenteRecuperada();
  } finally {
    fuente.probando = false;
  }
}
