/** Lo que tiene que recorrer el dedo para que cuente como deslizar, en píxeles. */
export const MIN_DESLIZAR = 40;

type Punto = Pick<PointerEvent, 'clientX' | 'clientY'>;

/** Pasar de una cosa a otra deslizando en horizontal. `alDeslizar(1)` es la siguiente: el dedo va hacia la izquierda. */
export function crearDeslizar(alDeslizar: (sentido: -1 | 1) => void) {
  let inicio: { x: number; y: number } | null = null;
  let deslizado = false;
  return {
    baja(e: Punto) {
      inicio = { x: e.clientX, y: e.clientY };
      deslizado = false;
    },
    sube(e: Punto) {
      if (!inicio) return;
      const dx = e.clientX - inicio.x;
      const dy = e.clientY - inicio.y;
      inicio = null;
      if (Math.abs(dx) < MIN_DESLIZAR || Math.abs(dx) < Math.abs(dy) * 1.5) return;
      deslizado = true;
      alDeslizar(dx < 0 ? 1 : -1);
    },
    /** El sistema se quedó con el gesto (bajar la página). */
    cancela() {
      inicio = null;
    },
    /** El clic que llega al levantar el dedo tras deslizar no pulsa nada. */
    filtra(e: Pick<Event, 'stopPropagation' | 'preventDefault'>) {
      if (!deslizado) return;
      deslizado = false;
      e.stopPropagation();
      e.preventDefault();
    },
  };
}
