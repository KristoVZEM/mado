import type { Prioridad } from '../http.ts';

export interface Reloj {
  now(): number;
  sleep(ms: number): Promise<void>;
}

/** La espera de turno de una prioridad. */
export interface Turno {
  esperar(): Promise<void>;
}

const RELOJ_REAL: Reloj = { now: Date.now, sleep: (ms) => new Promise((r) => setTimeout(r, ms)) };

/**
 * Ventana deslizante de un minuto: como mucho `porMinuto` peticiones; las demás esperan su turno. Las de prioridad `baja`
 * dejan `reserva` huecos libres: una tarea de fondo larga no hace esperar un minuto a lo que abre el usuario.
 */
export function crearLimitador(porMinuto: number, reloj: Reloj = RELOJ_REAL, reserva = 0) {
  const marcas: number[] = [];

  /** Cada prioridad tiene su cola: mientras una espera, la otra puede pasar si le queda sitio. */
  function crearTurno(tope: number): Turno {
    let cola: Promise<void> = Promise.resolve();
    return {
      esperar() {
        const mio = cola.then(async () => {
          for (;;) {
            const t = reloj.now();
            while (marcas.length > 0 && marcas[0]! <= t - 60_000) marcas.shift();
            if (marcas.length < tope) {
              marcas.push(t);
              return;
            }
            await reloj.sleep(marcas[marcas.length - tope]! + 60_000 - t);
          }
        });
        cola = mio.catch(() => {});
        return mio;
      },
    };
  }

  const turnos: Record<Prioridad, Turno> = { alta: crearTurno(porMinuto), baja: crearTurno(Math.max(1, porMinuto - reserva)) };
  return { esperar: turnos.alta.esperar, conPrioridad: (p: Prioridad): Turno => turnos[p] };
}
