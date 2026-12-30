import type { Idioma, Playable } from '../../../core/src/index.ts';

/** A cuántos segundos del final se busca el vídeo del episodio siguiente. */
export const PREPARAR_S = 120;
/** Por debajo de esta duración no se prepara nada (clips, duración mal leída). */
const DURACION_MINIMA_S = 60;
/** Lo que vale una dirección ya resuelta: algunas llevan un permiso que caduca. */
const VALIDEZ_MS = 5 * 60_000;

export function tocaPreparar(posicion: number, duracion: number): boolean {
  return duracion >= DURACION_MINIMA_S && duracion - posicion <= PREPARAR_S;
}

/**
 * Guarda el vídeo del episodio siguiente, resuelto antes de que haga falta. Solo recuerda uno, y se entrega una sola
 * vez: si no sirve al reproducirlo, el siguiente intento vuelve a la fuente.
 */
export function crearPreparado(deps: {
  resolver: (slug: string, numero: number, idioma: Idioma) => Promise<Playable>;
  ahora?: () => number;
}) {
  const ahora = deps.ahora ?? Date.now;
  let guardado: { clave: string; desde: number; playable: Promise<Playable | null> } | null = null;
  const claveDe = (slug: string, numero: number, idioma: Idioma) => `${slug}/${numero}/${idioma}`;

  return {
    preparar(slug: string, numero: number, idioma: Idioma): void {
      const clave = claveDe(slug, numero, idioma);
      if (guardado?.clave === clave && ahora() - guardado.desde < VALIDEZ_MS) return;
      // Si falla no se avisa: al abrir el episodio se resuelve como siempre, y ahí sí se ve el error.
      guardado = { clave, desde: ahora(), playable: deps.resolver(slug, numero, idioma).catch(() => null) };
    },
    /** `null` si no hay nada preparado que sirva para ese episodio, idioma y servidor preferido. */
    async tomar(slug: string, numero: number, idioma: Idioma, preferido: string | undefined): Promise<Playable | null> {
      if (guardado?.clave !== claveDe(slug, numero, idioma)) return null;
      const { desde, playable } = guardado;
      guardado = null;
      if (ahora() - desde >= VALIDEZ_MS) return null;
      const p = await playable;
      return p && (preferido === undefined || p.servidor === preferido) ? p : null;
    },
  };
}
