import { tick } from 'svelte';
import { invoke } from '@tauri-apps/api/core';
import { funciones } from './sistema.ts';

/** Por debajo de este ancho la interfaz táctil es la del móvil; desde ahí, la de escritorio con zonas de toque grandes. */
const MOVIL = '(max-width: 599.98px)';

export const pantalla = $state({
  /** Distribución de móvil: píldora abajo, filas de tres pósteres y Ficha en una columna. Siempre `false` en escritorio. */
  movil: false,
  /** Alto de la imagen que llega hasta arriba (la cabecera de Inicio, la de la Ficha); 0 si la pantalla no tiene. */
  altoImagen: 0,
  /** Lo que se ha bajado en la página, en píxeles. Solo se mantiene al día en táctil. */
  bajado: 0,
});

/** La hora y los iconos del sistema caen sobre la imagen de arriba, no sobre el fondo de la página. */
export function sobreImagen(): boolean {
  return pantalla.altoImagen > 0 && pantalla.bajado < pantalla.altoImagen * 0.6;
}

/** Acción para la imagen que llega hasta arriba: anota su alto mientras está en pantalla. */
export function imagenArriba(nodo: HTMLElement): { destroy: () => void } {
  const observador = new ResizeObserver(() => (pantalla.altoImagen = nodo.offsetHeight));
  pantalla.altoImagen = nodo.offsetHeight;
  observador.observe(nodo);
  return {
    destroy() {
      observador.disconnect();
      pantalla.altoImagen = 0;
    },
  };
}

interface Bordes {
  arriba: number;
  abajo: number;
  teclado: boolean;
}

function aplicarBordes({ arriba, abajo, teclado }: Bordes): void {
  const raiz = document.documentElement;
  raiz.style.setProperty('--borde-arriba', `${arriba}px`);
  raiz.style.setProperty('--borde-abajo', `${abajo}px`);
  raiz.toggleAttribute('data-teclado', teclado);
}

/**
 * Marca el documento con `data-tactil` y `data-movil`, de los que cuelgan los estilos, y mantiene al día lo que tapan las
 * barras del sistema. En escritorio no hace nada. Devuelve cómo detenerlo.
 */
export function iniciarPantalla(): () => void {
  if (!funciones.tactil) return () => {};
  const raiz = document.documentElement;
  const ancho = globalThis.matchMedia?.(MOVIL);
  const alCambiarAncho = () => {
    pantalla.movil = ancho?.matches ?? false;
    raiz.toggleAttribute('data-movil', pantalla.movil);
  };
  const alBajar = () => (pantalla.bajado = window.scrollY);
  const alCambiarBordes = (e: Event) => aplicarBordes((e as CustomEvent<Bordes>).detail);

  raiz.toggleAttribute('data-tactil', true);
  alCambiarAncho();
  ancho?.addEventListener('change', alCambiarAncho);
  window.addEventListener('scroll', alBajar, { passive: true });
  window.addEventListener('mado:bordes', alCambiarBordes);
  invoke<Bordes | null>('pantalla_bordes')
    .then((b) => b && aplicarBordes(b))
    .catch((e) => console.error('bordes de la pantalla:', e));

  return () => {
    ancho?.removeEventListener('change', alCambiarAncho);
    window.removeEventListener('scroll', alBajar);
    window.removeEventListener('mado:bordes', alCambiarBordes);
    raiz.removeAttribute('data-tactil');
    raiz.removeAttribute('data-movil');
    pantalla.movil = false;
  };
}

/**
 * Acción para una línea de botones que se desliza: deja a la vista el elegido, también al cambiar. `elegido` solo sirve para
 * saber que cambió; cuál es lo dicen los atributos del botón.
 */
export function elegidoALaVista(linea: HTMLElement, _elegido: unknown): { update: () => void } {
  const mover = () => {
    if (!pantalla.movil) return;
    const boton = linea.querySelector<HTMLElement>('[aria-pressed="true"], [aria-selected="true"], [aria-current="page"]');
    if (boton) linea.scrollLeft += boton.getBoundingClientRect().left + boton.offsetWidth / 2 - (linea.getBoundingClientRect().left + linea.clientWidth / 2);
  };
  void tick().then(mover);
  return { update: () => void tick().then(mover) };
}

/** Iconos oscuros en las barras del sistema, para cuando detrás hay un fondo claro. */
export function iconosOscuros(oscuros: boolean): Promise<void> {
  return invoke('pantalla_iconos', { oscuros });
}

/** Acción: al aparecer, el elemento se pone a la vista. En el móvil, un aviso al final de la página quedaría fuera. */
export function aLaVista(nodo: HTMLElement): void {
  if (funciones.tactil) nodo.scrollIntoView({ block: 'center', behavior: 'smooth' });
}
