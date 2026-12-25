import { debeGuardar } from './progreso.ts';

export interface DependenciasGuardado {
  /** Lo que dice el reproductor en este momento. */
  video: () => { posicion: number; duracion: number; velocidad: number };
  guardar: (posicion: number, duracion: number) => Promise<void>;
  marcarVisto: () => Promise<void>;
  alFallar: (e: unknown) => void;
  /** Reloj inyectable para las pruebas. */
  ahora?: () => number;
}

/** Cuándo se guarda el progreso de un episodio y cuándo pasa a visto. Uno por pantalla. */
export function crearGuardado(d: DependenciasGuardado) {
  const ahora = d.ahora ?? Date.now;
  let visto = false;
  let ultimoMs = ahora();
  let ultimaPosicion = 0;

  return {
    /** El vídeo acaba de cargarse en `posicion`: se cuenta desde ahí. */
    empezarEn(posicion: number): void {
      ultimoMs = ahora();
      ultimaPosicion = posicion;
    },

    /** Guarda la posición actual si toca (o siempre, con `forzar`). No hace nada si ya está visto. */
    guardar(forzar = false): Promise<void> {
      const { posicion, duracion, velocidad } = d.video();
      if (visto || duracion <= 0 || !(posicion > 0)) return Promise.resolve();
      const ahoraMs = ahora();
      if (!forzar && !debeGuardar({ ahoraMs, ultimoMs, posicion, ultimaPosicion, velocidad })) return Promise.resolve();
      ultimoMs = ahoraMs;
      ultimaPosicion = posicion;
      return d.guardar(posicion, duracion).catch(d.alFallar);
    },

    /** Marca el episodio como visto una sola vez. */
    marcarVisto(): void {
      if (visto) return;
      visto = true;
      d.marcarVisto().catch(d.alFallar);
    },
  };
}
