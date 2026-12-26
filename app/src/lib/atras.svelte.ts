import { untrack } from 'svelte';
import { onBackButtonPress } from '@tauri-apps/api/app';
import { abrir, cerrarSuperior, irASeccion, nav } from './navegacion.svelte.ts';
import { SECCION_INICIAL } from './carril.ts';
import { funciones } from './sistema.ts';

/** Lo que hay abierto encima de la pantalla (un menú, un panel): se cierra de lo último a lo primero. */
let abiertos = $state.raw<(() => void)[]>([]);

/** Mientras dure, Atrás llama a `cerrar` antes que a la navegación. Devuelve cómo quitarlo: vale como limpieza de un efecto. */
export function alAtras(cerrar: () => void): () => void {
  // Sin `untrack`, el efecto que lo llama dependería de la lista que él mismo cambia.
  untrack(() => (abiertos = [...abiertos, cerrar]));
  return () => untrack(() => (abiertos = abiertos.filter((c) => c !== cerrar)));
}

/** Si queda algo que cerrar dentro de Mado. En Inicio y sin nada abierto, Atrás es del sistema y sale de la app. */
export function quedaAtras(): boolean {
  return abiertos.length > 0 || nav.superior !== null || nav.seccion !== SECCION_INICIAL;
}

/** Un paso atrás: lo abierto encima; del Reproductor a su Ficha; de la Ficha a donde se estaba; de otra sección a Inicio. */
export function irAtras(): void {
  const cerrar = abiertos.at(-1);
  if (cerrar) cerrar();
  else if (nav.superior?.tipo === 'reproducir') abrir({ tipo: 'ficha', anime: nav.superior.anime });
  else if (nav.superior) cerrarSuperior();
  else if (nav.seccion !== SECCION_INICIAL) irASeccion(SECCION_INICIAL);
}

/** El botón o el gesto Atrás de Android. Solo se escucha mientras queda algo que cerrar. Devuelve cómo detenerlo. */
export function escucharAtras(): () => void {
  if (!funciones.tactil) return () => {};
  // En cadena: apuntarse y borrarse son órdenes asíncronas y no deben cruzarse.
  let turno: Promise<unknown> = Promise.resolve();
  return $effect.root(() => {
    const queda = $derived(quedaAtras());
    $effect(() => {
      if (!queda) return;
      const oyente = turno.then(() => onBackButtonPress(irAtras));
      turno = oyente.catch((e) => console.error('botón Atrás:', e));
      return () => {
        turno = oyente.then((o) => o.unregister()).catch((e) => console.error('botón Atrás:', e));
      };
    });
  });
}
