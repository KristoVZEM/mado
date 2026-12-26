// Toques sobre la imagen del vídeo: uno enseña u oculta los controles y dos seguidos en un lado saltan. Lógica pura; el
// temporizador se inyecta en las pruebas.

export type Zona = 'izquierda' | 'centro' | 'derecha';

/** Entre un toque y el siguiente, para que cuenten como seguidos. */
export const MS_DOBLE = 280;

/** El lado es el tercio de fuera; el centro queda para enseñar los controles al momento. */
export function zonaDe(x: number, ancho: number): Zona {
  if (!(ancho > 0)) return 'centro';
  const f = x / ancho;
  return f < 0.36 ? 'izquierda' : f > 0.64 ? 'derecha' : 'centro';
}

interface Deps {
  alternar: () => void;
  /** `veces`: saltos seguidos en ese lado, contando este. */
  saltar: (sentido: -1 | 1, veces: number) => void;
  esperar?: (f: () => void, ms: number) => unknown;
  olvidar?: (t: unknown) => void;
}

/**
 * En los lados, el primer toque espera por si llega el segundo. Tras un salto, cada toque más en el mismo lado salta otra vez.
 */
export function crearToques({ alternar, saltar, esperar = setTimeout, olvidar = (t) => clearTimeout(t as number) }: Deps) {
  let zona: Zona | null = null;
  let saltos = 0;
  let espera: unknown;

  function terminar() {
    olvidar(espera);
    zona = null;
    saltos = 0;
  }

  return {
    tocar(nueva: Zona) {
      const seguido = nueva !== 'centro' && nueva === zona;
      if (!seguido) {
        const pendiente = zona !== null && saltos === 0;
        terminar();
        // Dos toques en sitios distintos son dos toques sueltos: el primero no se pierde.
        if (pendiente) alternar();
      }
      if (nueva === 'centro') return alternar();
      olvidar(espera);
      zona = nueva;
      if (seguido) saltar(nueva === 'izquierda' ? -1 : 1, ++saltos);
      espera = esperar(() => {
        const suelto = saltos === 0;
        terminar();
        if (suelto) alternar();
      }, MS_DOBLE);
    },
    terminar,
  };
}
