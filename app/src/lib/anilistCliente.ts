import { fetch as fetchDeTauri } from '@tauri-apps/plugin-http';
import { crearClienteAnilist, crearLimitador } from '../../../core/src/index.ts';
import { leerTokenAnilist } from './datos.ts';

/**
 * Todas las peticiones a AniList comparten este limitador de 20 por minuto (el tope real es 30). Las tareas de fondo usan 14
 * como mucho: el resto queda para lo que abre el usuario.
 */
export const limitadorAnilist = crearLimitador(20, undefined, 6);

/** Peticiones públicas (Ficha, agenda, populares): sin cuenta. */
export const clienteAnilist = crearClienteAnilist({
  fetch: fetchDeTauri as typeof fetch,
  limitador: limitadorAnilist,
});

/** Las públicas de las tareas de fondo (emparejador y repasos al abrir). */
export const clienteAnilistFondo = crearClienteAnilist({
  fetch: fetchDeTauri as typeof fetch,
  limitador: limitadorAnilist.conPrioridad('baja'),
});

let tokenEnMemoria: string | null | undefined;

/** Tras conectar o desconectar, el siguiente uso vuelve a leer el almacén de credenciales. */
export function olvidarTokenEnMemoria() {
  tokenEnMemoria = undefined;
}

/** Peticiones de la cuenta: llevan el token del almacén (se lee una vez y se guarda en memoria). */
export const clienteCuenta = crearClienteAnilist({
  fetch: fetchDeTauri as typeof fetch,
  limitador: limitadorAnilist,
  token: async () => {
    if (tokenEnMemoria === undefined) tokenEnMemoria = await leerTokenAnilist();
    return tokenEnMemoria;
  },
});
