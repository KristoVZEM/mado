import { invoke } from '@tauri-apps/api/core';

export type EstadoFila = 'pendiente' | 'descargando' | 'pausada' | 'error' | 'completa';
export type MotivoDescarga =
  | 'sin_red'
  | 'bloqueo'
  | 'fuente_cambio'
  | 'servidor'
  | 'disco'
  | 'sin_carpeta'
  | 'sin_servidor';
export type IdiomaDescarga = 'SUB' | 'DUB';

export interface FilaDescarga {
  aid: number;
  numero: number;
  idioma: IdiomaDescarga;
  slug: string;
  titulo: string;
  raiz: string;
  carpeta: string;
  archivo: string;
  estado: EstadoFila;
  motivo: MotivoDescarga | null;
  orden: number;
  servidor: string | null;
  hechos: number;
  total: number | null;
  bytes: number;
  creadaEn: number;
  completadaEn: number | null;
  /** `true`: estaba completa y su archivo ya no está; `null`: no se pudo saber. */
  falta: boolean | null;
}

export interface Activa {
  aid: number;
  numero: number;
  hechos: number;
  total: number | null;
  bytes: number;
  velocidad: number;
}

export interface EstadoCola {
  activa: Activa | null;
  pausada: boolean;
  motivoCola: MotivoDescarga | null;
  /** La cola espera porque se está viendo algo en streaming. */
  streaming: boolean;
  cambio: number;
}

export interface CarpetaDescargas {
  ruta: string;
  libre: number | null;
}

export const listarDescargas = () => invoke<FilaDescarga[]>('descargas_listar');

export const encolarDescargas = (
  serie: { aid: number; slug: string; titulo: string },
  numeros: number[],
  idioma: IdiomaDescarga,
  reemplazar = false,
) =>
  invoke<number>('descargas_encolar', {
    aid: serie.aid,
    numeros,
    idioma,
    slug: serie.slug,
    titulo: serie.titulo,
    reemplazar,
  });

export const pausarTodo = (pausar: boolean) => invoke<void>('descargas_pausar_todo', { pausar });
export const pausarDescarga = (aid: number, numero: number) => invoke<void>('descargas_pausar', { aid, numero });
export const reanudarDescarga = (aid: number, numero: number) => invoke<void>('descargas_reanudar', { aid, numero });
export const cancelarDescarga = (aid: number, numero: number) => invoke<void>('descargas_cancelar', { aid, numero });
/** `numeros` en `null`: todas las descargas de la serie. Devuelve cuántas se borraron. */
export const borrarDescargas = (aid: number, numeros: number[] | null = null) =>
  invoke<number>('descargas_borrar', { aid, numeros });
export const carpetaDescargas = () => invoke<CarpetaDescargas>('descargas_carpeta');
export const elegirCarpetaDescargas = () => invoke<CarpetaDescargas | null>('elegir_carpeta_descargas');
/** Sin `aid`, abre la carpeta raíz de descargas. */
export const abrirCarpetaDescargas = (aid: number | null = null) => invoke<void>('abrir_carpeta_descargas', { aid });
