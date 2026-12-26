import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import { guardarAjusteSilencioso } from './ajustes.svelte.ts';
import { elegirCopia, exportarDatos, guardarRegistro, listarRespaldos, soltarElegido, type Elegido } from './archivos.ts';
import { carpetaRespaldos, guardarAjuste, leerAjuste, limpiarCacheTmdb, restaurarCopia } from './datos.ts';
import { autoRespaldoDe, nombreCopia } from './datosAjustes.ts';
import { textoDeError } from './errores.ts';
import { funciones } from './sistema.ts';

/** Copias, imágenes guardadas y registro: el estado y las acciones de Ajustes, sin nada de cómo se pintan. */
export class TareasDatos {
  autoRespaldo = $state(0);
  carpeta = $state('');
  /** `true` si la carpeta de las copias la eligió el usuario (no es la de por defecto). */
  carpetaElegida = $state(false);
  /** Copia elegida para restaurar, a la espera de confirmar. */
  porRestaurar = $state<Elegido | null>(null);
  /** Android: las copias que guarda la app, para restaurarlas desde aquí. */
  respaldos = $state<string[]>([]);
  mensaje = $state('');
  falloMensaje = $state(false);
  ocupado = $state(false);

  async cargar(): Promise<void> {
    this.autoRespaldo = autoRespaldoDe(await leerAjuste('auto_respaldo').catch(() => null));
    if (funciones.carpetas) await this.#cargarCarpeta();
    else this.respaldos = await listarRespaldos().catch(() => []);
  }

  async #cargarCarpeta(): Promise<void> {
    this.carpetaElegida = ((await leerAjuste('carpeta_respaldos').catch(() => '')) ?? '') !== '';
    this.carpeta = await carpetaRespaldos().catch(() => '');
  }

  avisar(texto: string, fallo = false): void {
    this.mensaje = texto;
    this.falloMensaje = fallo;
  }

  /** Lanza la tarea con los botones bloqueados; si falla, lo cuenta empezando por `alFallar`. */
  async #hacer(alFallar: string, tarea: () => Promise<void>): Promise<void> {
    this.ocupado = true;
    this.avisar('');
    try {
      await tarea();
    } catch (e) {
      console.error(e);
      this.avisar(`${alFallar} ${textoDeError(e)}`, true);
    } finally {
      this.ocupado = false;
    }
  }

  exportar(): Promise<void> {
    return this.#hacer('No se pudo guardar la copia.', async () => {
      const donde = await exportarDatos(nombreCopia(Date.now()));
      if (donde !== null) this.avisar(`Copia guardada ${funciones.carpetas ? 'en' : 'como'} ${donde}`);
    });
  }

  async elegirCarpeta(): Promise<void> {
    try {
      const ruta = await open({ directory: true, defaultPath: this.carpeta || undefined, title: 'Carpeta de las copias automáticas' });
      if (typeof ruta !== 'string') return;
      await this.#cambiarCarpeta(ruta, `Las copias automáticas irán a ${ruta}`);
    } catch (e) {
      this.#falloCarpeta(e);
    }
  }

  async carpetaPorDefecto(): Promise<void> {
    try {
      await this.#cambiarCarpeta('', 'Las copias automáticas vuelven a la carpeta de la app.');
    } catch (e) {
      this.#falloCarpeta(e);
    }
  }

  async #cambiarCarpeta(ruta: string, aviso: string): Promise<void> {
    await guardarAjuste('carpeta_respaldos', ruta);
    await this.#cargarCarpeta();
    this.avisar(aviso);
  }

  #falloCarpeta(e: unknown): void {
    console.error(e);
    this.avisar(`No se pudo cambiar la carpeta. ${textoDeError(e)}`, true);
  }

  elegirParaRestaurar(): Promise<void> {
    return this.#hacer('No se pudo elegir la copia.', async () => {
      this.porRestaurar = await elegirCopia(this.carpeta);
    });
  }

  noRestaurar(): void {
    this.porRestaurar = null;
    void soltarElegido('copia');
  }

  async restaurar(): Promise<void> {
    if (this.porRestaurar === null) return;
    const { ruta } = this.porRestaurar;
    this.ocupado = true;
    try {
      await restaurarCopia(ruta);
      this.porRestaurar = null;
      this.avisar('Copia restaurada. La app se recarga para mostrar los datos nuevos…');
      // Todo lo que la pantalla tenía en memoria es de los datos de antes: se recarga entera.
      setTimeout(() => location.reload(), 1500);
    } catch (e) {
      console.error(e);
      this.porRestaurar = null;
      this.avisar(`No se pudo restaurar; tus datos siguen como estaban. ${textoDeError(e)}`, true);
    } finally {
      void soltarElegido('copia');
      this.ocupado = false;
    }
  }

  cambiarAutoRespaldo(posicion: number): void {
    this.autoRespaldo = posicion;
    guardarAjusteSilencioso('auto_respaldo', String(posicion));
  }

  limpiarTmdb(): Promise<void> {
    return this.#hacer('No se pudo limpiar.', async () => {
      const n = await limpiarCacheTmdb();
      this.avisar(n === 0 ? 'No había nada guardado.' : `Listo: se borraron los logos y fondos de ${n} ${n === 1 ? 'serie' : 'series'}.`);
    });
  }

  async abrirRegistros(): Promise<void> {
    this.avisar('');
    try {
      await invoke('abrir_registros');
    } catch (e) {
      console.error(e);
      this.avisar(`No se pudo abrir la carpeta. ${textoDeError(e)}`, true);
    }
  }

  guardarRegistro(): Promise<void> {
    return this.#hacer('No se pudo guardar el registro.', async () => {
      const nombre = await guardarRegistro();
      if (nombre !== null) this.avisar(`Registro guardado como ${nombre}`);
    });
  }
}
