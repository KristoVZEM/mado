<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import FilaAjuste from '../lib/componentes/FilaAjuste.svelte';
  import { ajustes, guardarAjusteSilencioso } from '../lib/ajustes.svelte.ts';
  import { actualizacion, buscarActualizacion } from '../lib/actualizacion.svelte.ts';
  import { elegirCopia, exportarDatos, guardarRegistro, listarRespaldos, soltarElegido, type Elegido } from '../lib/archivos.ts';
  import { carpetaRespaldos, guardarAjuste, leerAjuste, limpiarCacheTmdb, restaurarCopia } from '../lib/datos.ts';
  import { AUTO_RESPALDOS, ESPERAS_CONEXION, autoRespaldoDe, nombreCopia, nombreRespaldo } from '../lib/datosAjustes.ts';
  import { textoDeError } from '../lib/errores.ts';
  import { aLaVista } from '../lib/pantalla.svelte.ts';
  import { funciones } from '../lib/sistema.ts';

  let autoRespaldo = $state(0);
  let carpeta = $state('');
  /** `true` si la carpeta de las copias la eligió el usuario (no es la de por defecto). */
  let carpetaElegida = $state(false);
  /** Copia elegida para restaurar, a la espera de confirmar. */
  let porRestaurar = $state<Elegido | null>(null);
  /** Android: las copias que guarda la app, para restaurarlas desde aquí. */
  let respaldos = $state<string[]>([]);
  let respaldo = $state('');
  let mensaje = $state('');
  let falloMensaje = $state(false);
  let ocupado = $state(false);
  let versionInstalada = $state('');

  onMount(async () => {
    getVersion().then((v) => (versionInstalada = v), () => {});
    autoRespaldo = autoRespaldoDe(await leerAjuste('auto_respaldo').catch(() => null));
    if (funciones.carpetas) await cargarCarpeta();
    else {
      respaldos = await listarRespaldos().catch(() => []);
      respaldo = respaldos[0] ?? '';
    }
  });

  async function cargarCarpeta() {
    carpetaElegida = ((await leerAjuste('carpeta_respaldos').catch(() => '')) ?? '') !== '';
    carpeta = await carpetaRespaldos().catch(() => '');
  }

  function avisar(texto: string, fallo = false) {
    mensaje = texto;
    falloMensaje = fallo;
  }

  async function exportar() {
    ocupado = true;
    avisar('');
    try {
      const donde = await exportarDatos(nombreCopia(Date.now()));
      if (donde === null) return; // canceló
      avisar(`Copia guardada ${funciones.carpetas ? 'en' : 'como'} ${donde}`);
    } catch (e) {
      console.error(e);
      avisar(`No se pudo guardar la copia. ${textoDeError(e)}`, true);
    } finally {
      ocupado = false;
    }
  }

  async function elegirCarpeta() {
    try {
      const ruta = await open({ directory: true, defaultPath: carpeta || undefined, title: 'Carpeta de las copias automáticas' });
      if (typeof ruta !== 'string') return;
      await guardarAjuste('carpeta_respaldos', ruta);
      await cargarCarpeta();
      avisar(`Las copias automáticas irán a ${ruta}`);
    } catch (e) {
      console.error(e);
      avisar(`No se pudo cambiar la carpeta. ${textoDeError(e)}`, true);
    }
  }

  async function carpetaPorDefecto() {
    try {
      await guardarAjuste('carpeta_respaldos', '');
      await cargarCarpeta();
      avisar('Las copias automáticas vuelven a la carpeta de la app.');
    } catch (e) {
      console.error(e);
      avisar(`No se pudo cambiar la carpeta. ${textoDeError(e)}`, true);
    }
  }

  async function elegirParaRestaurar() {
    ocupado = true;
    avisar('');
    try {
      porRestaurar = await elegirCopia(carpeta);
    } catch (e) {
      console.error(e);
      avisar(`No se pudo elegir la copia. ${textoDeError(e)}`, true);
    } finally {
      ocupado = false;
    }
  }

  function noRestaurar() {
    porRestaurar = null;
    void soltarElegido('copia');
  }

  async function restaurar() {
    if (porRestaurar === null) return;
    const { ruta } = porRestaurar;
    ocupado = true;
    try {
      await restaurarCopia(ruta);
      porRestaurar = null;
      avisar('Copia restaurada. La app se recarga para mostrar los datos nuevos…');
      // Todo lo que la pantalla tenía en memoria es de los datos de antes: se recarga entera.
      setTimeout(() => location.reload(), 1500);
    } catch (e) {
      console.error(e);
      porRestaurar = null;
      avisar(`No se pudo restaurar; tus datos siguen como estaban. ${textoDeError(e)}`, true);
    } finally {
      void soltarElegido('copia');
      ocupado = false;
    }
  }

  function cambiarAutoRespaldo(v: string) {
    autoRespaldo = Number(v);
    guardarAjusteSilencioso('auto_respaldo', v);
  }

  function cambiarActualizarAlAbrir(activo: boolean) {
    ajustes.actualizarAlAbrir = activo;
    guardarAjusteSilencioso('actualizar_al_abrir', activo ? '1' : '0');
  }

  async function limpiarTmdb() {
    ocupado = true;
    avisar('');
    try {
      const n = await limpiarCacheTmdb();
      avisar(n === 0 ? 'No había nada guardado.' : `Listo: se borraron los logos y fondos de ${n} ${n === 1 ? 'serie' : 'series'}.`);
    } catch (e) {
      console.error(e);
      avisar(`No se pudo limpiar. ${textoDeError(e)}`, true);
    } finally {
      ocupado = false;
    }
  }

  async function abrirRegistros() {
    avisar('');
    try {
      await invoke('abrir_registros');
    } catch (e) {
      console.error(e);
      avisar(`No se pudo abrir la carpeta. ${textoDeError(e)}`, true);
    }
  }

  async function guardarElRegistro() {
    ocupado = true;
    avisar('');
    try {
      const nombre = await guardarRegistro();
      if (nombre !== null) avisar(`Registro guardado como ${nombre}`);
    } catch (e) {
      console.error(e);
      avisar(`No se pudo guardar el registro. ${textoDeError(e)}`, true);
    } finally {
      ocupado = false;
    }
  }

  function cambiarEspera(v: string) {
    ajustes.espera = Number(v);
    guardarAjusteSilencioso('espera_conexion', v);
  }
</script>

<h2>Datos y red</h2>

<FilaAjuste id="exportar" titulo="Exportar una copia de tus datos" ayuda="Guarda tu historial, favoritos y ajustes en un archivo .db que eliges tú.">
  <button id="exportar" onclick={exportar} disabled={ocupado}>Exportar…</button>
</FilaAjuste>

<FilaAjuste
  id="auto-respaldo"
  titulo="Copia automática"
  ayuda={`Se hace al abrir la app y se conservan las 5 últimas.${funciones.carpetas ? '' : ' Si desinstalas Mado, se borran: para no perder tus datos, exporta una copia.'}`}
>
  <select id="auto-respaldo" value={String(autoRespaldo)} onchange={(e) => cambiarAutoRespaldo(e.currentTarget.value)}>
    {#each AUTO_RESPALDOS as a, i (a.dias)}<option value={String(i)}>{a.nombre}</option>{/each}
  </select>
</FilaAjuste>

{#if funciones.carpetas}
  <FilaAjuste id="carpeta-copias" titulo="Carpeta de las copias automáticas" ayuda={carpeta || 'Carpeta de la app'}>
    <button id="carpeta-copias" onclick={elegirCarpeta}>Cambiar…</button>
    {#if carpetaElegida}<button onclick={carpetaPorDefecto}>Por defecto</button>{/if}
  </FilaAjuste>
{/if}

<FilaAjuste
  id="restaurar"
  titulo="Restaurar una copia"
  ayuda="Sustituye todos tus datos por los de una copia (.db). Antes se guardan los actuales, por si te arrepientes."
>
  <button id="restaurar" onclick={elegirParaRestaurar} disabled={ocupado || porRestaurar !== null}>Elegir copia…</button>
</FilaAjuste>

{#if respaldos.length > 0}
  <FilaAjuste id="respaldos" titulo="Copias guardadas en la app" ayuda="Las automáticas y la de antes de la última restauración.">
    <div class="acciones">
      <select id="respaldos" value={respaldo} onchange={(e) => (respaldo = e.currentTarget.value)} disabled={ocupado || porRestaurar !== null}>
        {#each respaldos as r (r)}<option value={r}>{nombreRespaldo(r)}</option>{/each}
      </select>
      <button
        onclick={() => (porRestaurar = { ruta: respaldo, nombre: nombreRespaldo(respaldo) })}
        disabled={ocupado || porRestaurar !== null}>Restaurar…</button
      >
    </div>
  </FilaAjuste>
{/if}

{#if porRestaurar !== null}
  <div class="confirmar" role="alertdialog" aria-label="Confirmar la restauración" use:aLaVista>
    <p>
      Vas a sustituir <strong>todos tus datos actuales</strong> (historial, favoritos, progreso, ajustes) por los de la copia
      <code>{porRestaurar.nombre}</code>.
      {#if funciones.carpetas}
        Los de ahora se guardan antes en <code>antes-de-restaurar.db</code>, en la carpeta <code>copias</code> de la app.
      {:else}
        Los de ahora se guardan antes: quedarán en «Copias guardadas en la app».
      {/if}
    </p>
    <div class="acciones">
      <button class="principal" onclick={restaurar} disabled={ocupado}>Sí, restaurar</button>
      <button onclick={noRestaurar} disabled={ocupado}>Cancelar</button>
    </div>
  </div>
{/if}

<FilaAjuste id="limpiar-tmdb" titulo="Limpiar las imágenes de TMDB guardadas" ayuda="Borra los logos y fondos guardados; se vuelven a pedir al abrir cada serie.">
  <button id="limpiar-tmdb" onclick={limpiarTmdb} disabled={ocupado}>Limpiar</button>
</FilaAjuste>

<FilaAjuste id="espera" titulo="Espera de conexión" ayuda="Cuánto se espera la respuesta de la fuente antes de darla por caída. Con una conexión lenta, sube el tiempo.">
  <select id="espera" value={String(ajustes.espera)} onchange={(e) => cambiarEspera(e.currentTarget.value)}>
    {#each ESPERAS_CONEXION as e, i (e.segundos)}<option value={String(i)}>{e.nombre}</option>{/each}
  </select>
</FilaAjuste>

{#if funciones.actualizar}
  <FilaAjuste
    id="buscar-actualizacion"
    titulo="Actualizaciones"
    ayuda={`${versionInstalada ? `Versión instalada: ${versionInstalada}. ` : ''}${actualizacion.mensaje}`.trim() || 'Comprueba si hay una versión nueva de Mado.'}
  >
    <button id="buscar-actualizacion" onclick={() => buscarActualizacion(true)} disabled={actualizacion.estado === 'comprobando' || actualizacion.estado === 'descargando'}>
      {actualizacion.estado === 'comprobando' ? 'Buscando…' : 'Buscar ahora'}
    </button>
  </FilaAjuste>

  <FilaAjuste id="actualizar-al-abrir" titulo="Comprobar al abrir" ayuda="Al abrir Mado mira, como mucho una vez al día, si hay una versión nueva. Nunca se instala sola ni durante un episodio.">
    <input id="actualizar-al-abrir" type="checkbox" checked={ajustes.actualizarAlAbrir} onchange={(e) => cambiarActualizarAlAbrir(e.currentTarget.checked)} />
  </FilaAjuste>
{/if}

<FilaAjuste
  id="registros"
  titulo="Registro de errores"
  ayuda={`Si algo falla, el detalle queda anotado en un archivo de texto${funciones.carpetas ? ' en esta carpeta' : ''}. No guarda tokens ni claves.`}
>
  {#if funciones.carpetas}
    <button id="registros" onclick={abrirRegistros}>Abrir carpeta</button>
  {:else}
    <button id="registros" onclick={guardarElRegistro} disabled={ocupado}>Guardar…</button>
  {/if}
</FilaAjuste>

{#if mensaje}
  <p class="mensaje" role={falloMensaje ? 'alert' : 'status'} class:error={falloMensaje} use:aLaVista>{mensaje}</p>
{/if}

<style>
  .acciones {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .mensaje {
    margin: 12px 0 0;
    overflow-wrap: anywhere;
  }
</style>
