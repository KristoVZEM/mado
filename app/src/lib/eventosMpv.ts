/** Propiedades que Rust observa en mpv (`reglas::OBSERVADAS`). */
export type PropiedadObservada =
  | 'pause' | 'time-pos' | 'duration' | 'eof-reached' | 'volume' | 'mute' | 'speed' | 'paused-for-cache' | 'seeking'
  | 'demuxer-cache-time';

/** Evento de Tauri `mpv` (`reglas::EventoMpv` en Rust). */
export type EventoMpv =
  | { tipo: 'propiedad'; nombre: PropiedadObservada; valor: boolean | number | null }
  | { tipo: 'fin'; motivo: 'eof' | 'stop' | 'quit' | 'error' | 'redirect' | 'otro' };

export interface EstadoReproductor {
  pausa: boolean;
  posicion: number;
  duracion: number;
  terminado: boolean;
  /** mpv avisó de que no pudo cargar o reproducir el vídeo actual (fin con motivo error). */
  falloCarga: boolean;
  volumen: number;
  velocidad: number;
  silencio: boolean;
  /** mpv se quedó sin datos y espera a que lleguen más. */
  pausadoPorCache: boolean;
  /** mpv está saltando a otro punto y aún no tiene imagen. */
  saltando: boolean;
  /** Segundo hasta el que llega lo ya descargado, o `null` si mpv no lo informa. */
  almacenadoHasta: number | null;
}

/** Aplica un evento de mpv al estado del reproductor. */
export function aplicarEvento(e: EstadoReproductor, evento: EventoMpv): void {
  if (evento.tipo === 'fin') {
    if (evento.motivo === 'error') e.falloCarga = true;
    return;
  }
  const { nombre, valor } = evento;
  if (nombre === 'pause') e.pausa = Boolean(valor);
  else if (nombre === 'duration') e.duracion = Number(valor ?? 0);
  else if (nombre === 'time-pos' && valor != null) e.posicion = Number(valor);
  else if (nombre === 'eof-reached') e.terminado = Boolean(valor);
  else if (nombre === 'volume' && valor != null) e.volumen = Number(valor);
  else if (nombre === 'mute') e.silencio = Boolean(valor);
  else if (nombre === 'speed' && valor != null) e.velocidad = Number(valor);
  else if (nombre === 'paused-for-cache') e.pausadoPorCache = Boolean(valor);
  else if (nombre === 'seeking') e.saltando = Boolean(valor);
  else if (nombre === 'demuxer-cache-time') e.almacenadoHasta = valor == null ? null : Number(valor);
}
