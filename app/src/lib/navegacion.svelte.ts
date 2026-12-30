import type { Idioma, ResultadoBusqueda } from '../../../core/src/index.ts';
import type { Pestana } from './biblioteca.ts';
import type { OrigenPedido } from './origenReproduccion.ts';
import { SIN_FILTROS, type Filtros } from './bibliotecaVista.ts';
import { SECCION_INICIAL, type Seccion } from './carril.ts';
import type { ListadoId } from './listados.ts';
import { pilaAlAbrir, pilaAlVolver } from './pila.ts';
import { claveDeVista } from './desplazamiento.ts';
import { irArriba, recordarDesplazamiento, restaurarDesplazamiento } from './desplazamientoApp.ts';

/** Lo que se abre encima de una sección. El Reproductor sale del armazón y ocupa toda la ventana. */
export type Superior =
  | { tipo: 'ficha'; anime: ResultadoBusqueda }
  | {
      tipo: 'reproducir';
      anime: ResultadoBusqueda;
      /** Números de todos los episodios, ordenados: sirven para calcular el siguiente. */
      numeros: number[];
      numero: number;
      idioma: Idioma;
      /** `local` fuerza el archivo descargado (pantalla Descargas); `stream` lo salta. Sin él, decide el Reproductor. */
      origen?: OrigenPedido;
    };

interface Estado {
  seccion: Seccion;
  superior: Superior | null;
  /** Se conserva al cambiar de sección (mientras la app está abierta). */
  catalogo: {
    texto: string;
    resultados: ResultadoBusqueda[];
    buscado: boolean;
    pendiente: boolean;
    /** Filas ya cargadas del Catálogo; `pagina` es la última pedida, `fin` que no quedan más y `guardada` que es la de otra vez. */
    listados: Partial<Record<ListadoId, { resultados: ResultadoBusqueda[]; pagina: number; fin: boolean; guardada?: boolean }>>;
    /** El listado que se está viendo entero, o `null` para ver las filas. */
    abierto: ListadoId | null;
    /** Sube cada vez que se pide la búsqueda (Ctrl+K): el Catálogo pone el cursor en su campo. */
    enfoque: number;
  };
  /** Pestaña y filtros de la Biblioteca: se conservan al volver de una Ficha y se reinician al cerrar la app. */
  biblioteca: { pestana: Pestana; filtros: Filtros };
  /** Alguien pidió ver las cuentas: Ajustes lo atiende abriendo esa parte y lo quita. */
  cuentasPedidas: boolean;
}

export const nav = $state<Estado>({
  seccion: SECCION_INICIAL,
  superior: null,
  catalogo: { texto: '', resultados: [], buscado: false, pendiente: false, listados: {}, abierto: null, enfoque: 0 },
  biblioteca: { pestana: 'todos', filtros: { ...SIN_FILTROS } },
  cuentasPedidas: false,
});

/** Fichas por las que se pasó hasta la actual; «Volver» las recorre hacia atrás. Detalle en `pila.ts`. */
let pila: Superior[] = [];

/** Sube con cada cambio de vista, aunque se vuelva a la misma. */
let movimientos = 0;

/**
 * Una marca de la navegación: si cambió entre dos lecturas, el usuario se movió (aunque haya vuelto a la misma vista, p.
 * ej. abrir y cerrar una Ficha). Sirve a lo que tarda en prepararse para no saltar a otra parte por sorpresa.
 */
export const marcaNavegacion = (): number => movimientos;

export function irASeccion(seccion: Seccion): void {
  movimientos++;
  pila = [];
  nav.superior = null;
  nav.seccion = seccion;
}

export function abrir(superior: Superior): void {
  // Se anota hasta dónde se había bajado en lo que se deja: al volver se recupera. Se hace antes de cambiar nada,
  // porque al desmontarse la pantalla la página se encoge y la posición se perdería.
  recordarDesplazamiento(claveDeVista(nav.superior, nav.seccion));
  movimientos++;
  const vieneDelReproductor = nav.superior?.tipo === 'reproducir';
  pila = pilaAlAbrir(pila, nav.superior, superior);
  nav.superior = superior;
  // Cerrar el Reproductor devuelve a la Ficha donde estaba; abrir una ficha desde cualquier otro sitio empieza arriba.
  if (superior.tipo !== 'ficha') return;
  if (vieneDelReproductor) restaurarDesplazamiento(claveDeVista(superior, nav.seccion));
  else irArriba();
}

/** «Volver» desde una ficha: a la ficha anterior si se llegó desde otra, o a la sección de origen. */
export function cerrarSuperior(): void {
  movimientos++;
  const r = pilaAlVolver(pila);
  pila = r.pila;
  nav.superior = r.destino;
  restaurarDesplazamiento(claveDeVista(nav.superior, nav.seccion));
}

/** Ctrl+K: va al Catálogo con el cursor en el campo de búsqueda. */
export function irABusqueda(): void {
  nav.catalogo.enfoque++;
  irASeccion('catalogo');
}

/** Va a Ajustes, a la parte de las cuentas. Con un episodio en marcha no se mueve. */
export function irACuentas(): void {
  if (nav.superior?.tipo === 'reproducir') return;
  nav.cuentasPedidas = true;
  irASeccion('ajustes');
}

/** Va a Catálogo con el texto puesto; Catálogo lanza la búsqueda al montarse. */
export function buscarEnCatalogo(texto: string): void {
  nav.catalogo.texto = texto;
  nav.catalogo.pendiente = true;
  nav.catalogo.abierto = null;
  irASeccion('catalogo');
}
