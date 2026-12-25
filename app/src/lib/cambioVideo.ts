import { SinServidor } from '../../../core/src/errors.ts';
import type { Idioma, Playable } from '../../../core/src/index.ts';
import { conExcluido } from './buffer.ts';
import { mensajeDeError } from './errores.ts';
import { cambiarIdioma } from './idioma.ts';
import { soloServidor } from './servidores.ts';

/** Lo que la pantalla enseña del vídeo. El Reproductor lo crea con `$state` y aquí se modifica. */
export interface EstadoVideo {
  fase: 'cargando' | 'listo' | 'error';
  mensaje: string;
  /** `null` mientras no se resuelve y también con un episodio descargado. */
  playable: Playable | null;
  cambiandoServidor: boolean;
  cambiandoIdioma: boolean;
}

export interface DependenciasCambio {
  idioma: () => Idioma;
  posicion: () => number;
  resolver: (idioma: Idioma, excluidos?: readonly string[], elegido?: string) => Promise<Playable>;
  cargar: (p: Playable, inicio?: number) => Promise<void>;
  /** El vídeo nuevo ya está cargado en ese segundo. */
  empezarEn: (posicion: number) => void;
  recordarServidor: (p: Playable) => void;
  alCambiarIdioma: (nuevo: Idioma) => void;
  avisar: (texto: string) => void;
  /** La pantalla sigue abierta: si no, lo que llegue tarde se descarta. */
  viva: () => boolean;
}

/** Cambio de servidor (a mano o porque el actual falló) y de idioma, sin perder el segundo. Uno por pantalla. */
export function crearCambioDeVideo(v: EstadoVideo, d: DependenciasCambio) {
  /** Servidores que en esta pantalla ya resolvieron pero no entregaron el vídeo. */
  let excluidos: string[] = [];
  /** El servidor actual ya se anotó como «el de la última vez». */
  let recordado = false;

  const ocupado = () => v.cambiandoServidor || v.cambiandoIdioma || !d.viva();

  async function cargarEnOtroServidor(p: Playable, retoma: number): Promise<void> {
    v.playable = p;
    recordado = false;
    await d.cargar(p, retoma > 0 ? retoma : undefined);
    if (!d.viva()) return;
    v.fase = 'listo';
    d.empezarEn(retoma);
    d.avisar(`Reproduciendo desde ${p.servidor ?? 'otro servidor'}.`);
  }

  return {
    /**
     * El usuario elige un servidor. Si no sirve, el vídeo actual sigue. Elegir a mano borra lo descartado por fallos:
     * si no, no se podría volver a un servidor que falló antes.
     */
    async elegirServidor(nombre: string, delEpisodio: string[]): Promise<void> {
      if (nombre === v.playable?.servidor || ocupado()) return;
      v.cambiandoServidor = true;
      const retoma = d.posicion();
      try {
        const { preferido, excluidos: fuera } = soloServidor(delEpisodio, nombre);
        const p = await d.resolver(d.idioma(), fuera, preferido);
        if (!d.viva()) return;
        excluidos = [];
        await cargarEnOtroServidor(p, retoma);
      } catch (e) {
        console.error(e);
        if (!d.viva()) return;
        d.avisar(e instanceof SinServidor ? `${nombre} no está disponible ahora para este episodio.` : `No se pudo cambiar de servidor: ${mensajeDeError(e)}`);
      } finally {
        v.cambiandoServidor = false;
      }
    },

    /** El servidor actual no entregó el vídeo: pasa al siguiente. Si no queda ninguno, la pantalla pasa a error. */
    async probarOtroServidor(): Promise<void> {
      if (ocupado()) return;
      const actual = v.playable?.servidor;
      v.cambiandoServidor = true;
      const retoma = d.posicion();
      const candidatos = conExcluido(excluidos, actual);
      try {
        if (actual === undefined) throw new SinServidor('no se sabe qué servidor falló', []);
        d.avisar(`${actual} no entregó el vídeo. Probando otro servidor…`);
        const p = await d.resolver(d.idioma(), candidatos);
        if (!d.viva()) return;
        excluidos = candidatos;
        await cargarEnOtroServidor(p, retoma);
      } catch (e) {
        console.error(e);
        if (!d.viva()) return;
        v.mensaje = e instanceof SinServidor
          ? 'El servidor no entregó el vídeo y no hay otro disponible para este episodio.'
          : mensajeDeError(e);
        v.fase = 'error';
      } finally {
        v.cambiandoServidor = false;
      }
    },

    /** Cambia SUB/DUB; si el idioma nuevo falla, el vídeo actual sigue. */
    async elegirIdioma(nuevo: Idioma): Promise<void> {
      if (nuevo === d.idioma() || v.cambiandoIdioma) return;
      v.cambiandoIdioma = true;
      try {
        const p = await cambiarIdioma({ nuevo, posicion: d.posicion(), resolver: (i) => d.resolver(i), cargar: d.cargar });
        if (!d.viva()) return;
        v.playable = p;
        // Otro idioma son otros embeds: lo descartado antes ya no cuenta.
        excluidos = [];
        recordado = false;
        d.alCambiarIdioma(nuevo);
        d.empezarEn(d.posicion());
      } catch (e) {
        console.error(e);
        if (d.viva()) d.avisar(`No se pudo cambiar a ${nuevo}: ${mensajeDeError(e)}`);
      } finally {
        v.cambiandoIdioma = false;
      }
    },

    /** El reproductor ya abrió el vídeo (conoce su duración): su servidor se recuerda, una vez por vídeo. */
    videoAbierto(): void {
      if (recordado || !v.playable) return;
      recordado = true;
      d.recordarServidor(v.playable);
    },
  };
}
