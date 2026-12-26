import type { Playable } from '../../../core/src/index.ts';
import * as mpv from './mpv.ts';
import { aplicarEvento, type EstadoReproductor } from './eventosMpv.ts';
import { alCerrar, esperarConTope } from './cierre.ts';
import { crearRetardo } from './retardo.ts';
import { crearCola } from './cola.ts';
import { validarUrlDeStream } from './url.ts';
import { VOLUMEN_PASO, limitarVolumen } from './volumen.ts';
import { HWDECS, REDIMENSIONES } from './reproduccion.ts';
import { ajustes, asegurarAjustes, guardarAjusteSilencioso } from './ajustes.svelte.ts';

/** Estado reactivo del reproductor, alimentado por los eventos de mpv (`aplicarEvento`). */
export const reproductor = $state<EstadoReproductor>({
  pausa: false,
  posicion: 0,
  duracion: 0,
  terminado: false,
  falloCarga: false,
  sinDecodificador: false,
  volumen: 100,
  velocidad: 1,
  silencio: false,
  pausadoPorCache: false,
  saltando: false,
  almacenadoHasta: null,
  flotante: false,
});

let iniciado: Promise<void> | null = null;
const enSerie = crearCola();
let mpvCreado = false;
let escuchando = false;

/**
 * Inicializa mpv una sola vez (la primera reproducción) y no se destruye al esconder la ventana: la ventana es
 * transparente y las pantallas que no son el Reproductor tapan el vídeo con fondo opaco. Solo se destruye al salir
 * (`cerrarReproductor`). La escucha de eventos va antes de crear mpv para no perder los primeros.
 */
function iniciarMpv(): Promise<void> {
  iniciado ??= (async () => {
    if (!escuchando) {
      await mpv.alEvento((evento) => aplicarEvento(reproductor, evento));
      escuchando = true;
    }
    await asegurarAjustes(); // el hwdec elegido hay que saberlo antes de crear mpv
    await mpv.iniciar((HWDECS[ajustes.hwdec] ?? HWDECS[0]).valor);
    mpvCreado = true;
    reproductor.volumen = ajustes.volumen;
    await mpv.fijar('volume', reproductor.volumen);
    await mpv.fijar('speed', ajustes.velocidad);
    await aplicarRedimension();
  })().catch((e) => {
    iniciado = null; // permite reintentar si falló
    throw e;
  });
  return iniciado;
}

/** Destruye mpv antes de salir de la app (X sin bandeja, actualizador). Nunca lanza y no espera más de 2 s. */
export async function cerrarReproductor(): Promise<void> {
  await esperarConTope(mpv.cerrar(), 2000);
  iniciado = null;
  mpvCreado = false;
}

/**
 * Pone en mpv la redimensión elegida en Ajustes. Si mpv todavía no se creó no hace nada: se aplicará al crearlo.
 * Nunca lanza: un fallo aquí no debe romper el ajuste ni la reproducción.
 */
export async function aplicarRedimension(): Promise<void> {
  if (!mpvCreado) return;
  const r = REDIMENSIONES[ajustes.redimension] ?? REDIMENSIONES[0];
  try {
    await mpv.fijar('keepaspect', r.mantenerProporcion);
    await mpv.fijar('panscan', r.panscan);
  } catch (e) {
    console.error('no se pudo aplicar la redimensión', e);
  }
}

/** Cambia la decodificación por hardware de mpv; vale desde el siguiente episodio. Nunca lanza. */
export async function aplicarHwdec(): Promise<void> {
  if (!mpvCreado) return;
  try {
    await mpv.fijar('hwdec', (HWDECS[ajustes.hwdec] ?? HWDECS[0]).valor);
  } catch (e) {
    console.error('no se pudo cambiar la decodificación', e);
  }
}

/**
 * Carga un Playable y empieza a reproducir, desde `inicio` segundos si se indica. Se serializa con
 * `detener` para que no se crucen.
 */
export function cargar(p: Playable, inicio?: number): Promise<void> {
  return enSerie(() => cargarAhora(p, inicio));
}

/** Como `cargar`, pero el episodio descargado de esa fila (`aid`, `numero`). */
export function cargarDescarga(aid: number, numero: number, inicio?: number): Promise<void> {
  return enSerie(async () => {
    await prepararCarga(inicio);
    await mpv.cargarDescarga(aid, numero, inicio);
    await mpv.fijar('pause', false);
  });
}

function reiniciarEspera(): void {
  reproductor.pausadoPorCache = false;
  reproductor.saltando = false;
  reproductor.almacenadoHasta = null;
}

async function prepararCarga(inicio?: number): Promise<void> {
  await iniciarMpv();
  reproductor.terminado = false;
  reproductor.falloCarga = false;
  reproductor.sinDecodificador = false;
  reproductor.posicion = inicio ?? 0;
  reproductor.duracion = 0;
  reiniciarEspera();
}

/** Cuerpo de `cargar` sin serializar; solo lo llama `cargar`. */
async function cargarAhora(p: Playable, inicio?: number): Promise<void> {
  const url = validarUrlDeStream(p.url);
  await prepararCarga(inicio);
  await mpv.cargar(p, url, inicio);
  await mpv.fijar('pause', false);
}

export function alternarPausa(): Promise<void> {
  return mpv.fijar('pause', !reproductor.pausa);
}

/** Al arrastrar el control se emiten decenas de valores: solo se guarda el último, 400 ms después. */
const guardarVolumen = crearRetardo<string>((v) => guardarAjusteSilencioso('volumen', v), 400);
alCerrar(() => guardarVolumen.vaciar());

/** Fija el volumen (0-100), lo recuerda para el próximo arranque y quita el silencio si sube. */
export async function fijarVolumen(n: number): Promise<void> {
  const v = limitarVolumen(n);
  ajustes.volumen = v;
  guardarVolumen.llamar(String(v));
  await mpv.fijar('volume', v);
  if (reproductor.silencio && v > 0) await mpv.fijar('mute', false);
}

/** Fija la velocidad de reproducción y la recuerda para los próximos episodios. */
export async function fijarVelocidad(v: number): Promise<void> {
  await mpv.fijar('speed', v);
  ajustes.velocidad = v;
  guardarAjusteSilencioso('velocidad', String(v));
}

/** Sube o baja el volumen un paso; `direccion` es 1 o -1. */
export function cambiarVolumen(direccion: 1 | -1): Promise<void> {
  return fijarVolumen(reproductor.volumen + direccion * VOLUMEN_PASO);
}

export function alternarSilencio(): Promise<void> {
  return mpv.fijar('mute', !reproductor.silencio);
}

/** Salto relativo en segundos (negativo para retroceder). */
export function saltarRelativo(segundos: number): Promise<void> {
  return mpv.saltar(segundos, 'relativo');
}

export function saltarAbsoluto(segundos: number): Promise<void> {
  return mpv.saltar(segundos, 'absoluto');
}

/** Detiene la reproducción y vacía la lista; mpv sigue vivo para el siguiente episodio. */
export function detener(): Promise<void> {
  return enSerie(detenerAhora);
}

/** Cuerpo de `detener` sin serializar; solo lo llama `detener`. */
async function detenerAhora(): Promise<void> {
  if (!iniciado) return;
  await mpv.detener();
  reproductor.posicion = 0;
  reproductor.duracion = 0;
  reproductor.terminado = false;
  reiniciarEspera();
}
