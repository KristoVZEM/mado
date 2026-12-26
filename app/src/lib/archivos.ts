import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import { exportarCopia } from './datos.ts';
import { funciones } from './sistema.ts';

/** Un archivo elegido por el usuario. `nombre` es para enseñarlo; en Android la ruta es la de una copia temporal. */
export interface Elegido {
  ruta: string;
  nombre: string;
}

const FILTRO = [{ name: 'Base de datos de Mado', extensions: ['db'] }];

/** Pide una copia de Mado. En Android, al terminar con ella hay que llamar a `soltarElegido`. */
export async function elegirCopia(carpeta: string): Promise<Elegido | null> {
  if (!funciones.carpetas) return invoke<Elegido | null>('archivos_elegir_copia');
  const ruta = await open({ defaultPath: carpeta || undefined, title: 'Elige la copia que quieres restaurar', filters: FILTRO });
  return typeof ruta === 'string' ? { ruta, nombre: ruta } : null;
}

/** Pide la copia de Ukiku y devuelve la carpeta donde está. En Android se eligen los archivos, y es una carpeta temporal. */
export async function elegirCopiaUkiku(): Promise<string | null> {
  if (!funciones.carpetas) return invoke<string | null>('archivos_elegir_ukiku');
  return open({ directory: true, multiple: false, title: 'Elegir la carpeta de la copia de Ukiku' });
}

/** Borra la copia temporal de lo elegido. En escritorio se lee el archivo original y no hay nada que borrar. */
export async function soltarElegido(uso: 'copia' | 'ukiku'): Promise<void> {
  if (!funciones.carpetas) await invoke('archivos_soltar', { uso }).catch((e) => console.error('copia temporal:', e));
}

/** Guarda una copia de los datos donde elija el usuario. Devuelve dónde quedó, o `null` si canceló. */
export async function exportarDatos(nombre: string): Promise<string | null> {
  if (!funciones.carpetas) return invoke<string | null>('archivos_exportar', { nombre });
  const ruta = await save({ defaultPath: nombre, filters: FILTRO });
  if (ruta !== null) await exportarCopia(ruta);
  return ruta;
}

/** Guarda el registro de errores donde elija el usuario. Solo en Android: en escritorio se abre su carpeta. */
export const guardarRegistro = () => invoke<string | null>('archivos_guardar_registro');

/** Rutas de las copias que guarda la app, la más reciente primero. Solo en Android: en escritorio se ven en su carpeta. */
export const listarRespaldos = () => invoke<string[]>('listar_respaldos');
