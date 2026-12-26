import { ajustes, guardarAjusteSilencioso } from './ajustes.svelte.ts';
import { conParte, valorDeTema, type ParteInicio, type TemaElegido } from './apariencia.ts';
import { aplicarHwdec, aplicarRedimension } from './reproductor.svelte.ts';

// Cambiar un ajuste: en memoria, en la base y, si hace falta, en el vídeo en marcha. Lo usan las pestañas de Ajustes y la
// página de Android. Los valores ya vienen validados.

const siNo = (activo: boolean) => (activo ? '1' : '0');

export function cambiarSaltoCorto(segundos: number): void {
  ajustes.saltoCorto = segundos;
  guardarAjusteSilencioso('salto_corto', String(segundos));
}

export function cambiarSaltoLargo(segundos: number): void {
  ajustes.saltoLargo = segundos;
  guardarAjusteSilencioso('salto_largo', String(segundos));
}

export function cambiarIdiomaDefecto(idioma: 'SUB' | 'DUB'): void {
  ajustes.idiomaDefecto = idioma;
  guardarAjusteSilencioso('idioma_defecto', siNo(idioma === 'DUB'));
}

export function cambiarRedimension(posicion: number): void {
  ajustes.redimension = posicion;
  guardarAjusteSilencioso('redimension', String(posicion));
  void aplicarRedimension();
}

export function cambiarHwdec(posicion: number): void {
  ajustes.hwdec = posicion;
  guardarAjusteSilencioso('hwdec', String(posicion));
  void aplicarHwdec();
}

export function cambiarSiguienteAuto(activo: boolean): void {
  ajustes.siguienteAuto = activo;
  guardarAjusteSilencioso('siguiente_auto', siNo(activo));
}

export function cambiarAniskip(activo: boolean): void {
  ajustes.aniskipActivo = activo;
  guardarAjusteSilencioso('aniskip_activo', siNo(activo));
}

export function cambiarRecordarServidor(activo: boolean): void {
  ajustes.recordarServidor = activo;
  guardarAjusteSilencioso('recordar_servidor', siNo(activo));
}

export function cambiarOrden(descendente: boolean): void {
  ajustes.ordenDescendente = descendente;
  guardarAjusteSilencioso('orden_episodios', siNo(descendente));
}

export function cambiarTema(tema: TemaElegido): void {
  ajustes.tema = tema;
  guardarAjusteSilencioso('tema', valorDeTema(tema));
}

export function cambiarAcento(posicion: number): void {
  ajustes.acento = posicion;
  guardarAjusteSilencioso('acento', String(posicion));
}

export function cambiarTamanoPosters(posicion: number): void {
  ajustes.tamanoPosters = posicion;
  guardarAjusteSilencioso('tamano_posters', String(posicion));
}

export function cambiarDifuminado(activo: boolean): void {
  ajustes.difuminarMiniaturas = activo;
  guardarAjusteSilencioso('difuminar_miniaturas', siNo(activo));
}

export function mostrarParte(parte: ParteInicio, visible: boolean): void {
  ajustes.inicioOcultas = conParte(ajustes.inicioOcultas, parte, !visible);
  guardarAjusteSilencioso('inicio_ocultas', String(ajustes.inicioOcultas));
}

export function cambiarActualizarAlAbrir(activo: boolean): void {
  ajustes.actualizarAlAbrir = activo;
  guardarAjusteSilencioso('actualizar_al_abrir', siNo(activo));
}

export function cambiarEspera(posicion: number): void {
  ajustes.espera = posicion;
  guardarAjusteSilencioso('espera_conexion', String(posicion));
}
