<script lang="ts">
  import { getVersion } from '@tauri-apps/api/app';
  import { onMount } from 'svelte';
  import FilaAjuste from '../lib/componentes/FilaAjuste.svelte';
  import { ajustes } from '../lib/ajustes.svelte.ts';
  import { actualizacion, buscarActualizacion } from '../lib/actualizacion.svelte.ts';
  import { cambiarActualizarAlAbrir, cambiarEspera } from '../lib/cambiosAjustes.ts';
  import { AUTO_RESPALDOS, ESPERAS_CONEXION, nombreRespaldo } from '../lib/datosAjustes.ts';
  import { aLaVista } from '../lib/pantalla.svelte.ts';
  import { funciones } from '../lib/sistema.ts';
  import { TareasDatos } from '../lib/tareasDatos.svelte.ts';

  const tareas = new TareasDatos();
  /** Android: la copia marcada en la lista de las que guarda la app. */
  let respaldo = $state('');
  let versionInstalada = $state('');

  onMount(async () => {
    getVersion().then((v) => (versionInstalada = v), () => {});
    await tareas.cargar();
    respaldo = tareas.respaldos[0] ?? '';
  });
</script>

<h2>Datos y red</h2>

<FilaAjuste id="exportar" titulo="Exportar una copia de tus datos" ayuda="Guarda tu historial, favoritos y ajustes en un archivo .db que eliges tú.">
  <button id="exportar" onclick={() => tareas.exportar()} disabled={tareas.ocupado}>Exportar…</button>
</FilaAjuste>

<FilaAjuste
  id="auto-respaldo"
  titulo="Copia automática"
  ayuda={`Se hace al abrir la app y se conservan las 5 últimas.${funciones.carpetas ? '' : ' Si desinstalas Mado, se borran: para no perder tus datos, exporta una copia.'}`}
>
  <select id="auto-respaldo" value={String(tareas.autoRespaldo)} onchange={(e) => tareas.cambiarAutoRespaldo(Number(e.currentTarget.value))}>
    {#each AUTO_RESPALDOS as a, i (a.dias)}<option value={String(i)}>{a.nombre}</option>{/each}
  </select>
</FilaAjuste>

{#if funciones.carpetas}
  <FilaAjuste id="carpeta-copias" titulo="Carpeta de las copias automáticas" ayuda={tareas.carpeta || 'Carpeta de la app'}>
    <button id="carpeta-copias" onclick={() => tareas.elegirCarpeta()}>Cambiar…</button>
    {#if tareas.carpetaElegida}<button onclick={() => tareas.carpetaPorDefecto()}>Por defecto</button>{/if}
  </FilaAjuste>
{/if}

<FilaAjuste
  id="restaurar"
  titulo="Restaurar una copia"
  ayuda="Sustituye todos tus datos por los de una copia (.db). Antes se guardan los actuales, por si te arrepientes."
>
  <button id="restaurar" onclick={() => tareas.elegirParaRestaurar()} disabled={tareas.ocupado || tareas.porRestaurar !== null}>Elegir copia…</button>
</FilaAjuste>

{#if tareas.respaldos.length > 0}
  <FilaAjuste id="respaldos" titulo="Copias guardadas en la app" ayuda="Las automáticas y la de antes de la última restauración.">
    <div class="acciones">
      <select id="respaldos" value={respaldo} onchange={(e) => (respaldo = e.currentTarget.value)} disabled={tareas.ocupado || tareas.porRestaurar !== null}>
        {#each tareas.respaldos as r (r)}<option value={r}>{nombreRespaldo(r)}</option>{/each}
      </select>
      <button
        onclick={() => (tareas.porRestaurar = { ruta: respaldo, nombre: nombreRespaldo(respaldo) })}
        disabled={tareas.ocupado || tareas.porRestaurar !== null}>Restaurar…</button
      >
    </div>
  </FilaAjuste>
{/if}

{#if tareas.porRestaurar !== null}
  <div class="confirmar" role="alertdialog" aria-label="Confirmar la restauración" use:aLaVista>
    <p>
      Vas a sustituir <strong>todos tus datos actuales</strong> (historial, favoritos, progreso, ajustes) por los de la copia
      <code>{tareas.porRestaurar.nombre}</code>.
      {#if funciones.carpetas}
        Los de ahora se guardan antes en <code>antes-de-restaurar.db</code>, en la carpeta <code>copias</code> de la app.
      {:else}
        Los de ahora se guardan antes: quedarán en «Copias guardadas en la app».
      {/if}
    </p>
    <div class="acciones">
      <button class="principal" onclick={() => tareas.restaurar()} disabled={tareas.ocupado}>Sí, restaurar</button>
      <button onclick={() => tareas.noRestaurar()} disabled={tareas.ocupado}>Cancelar</button>
    </div>
  </div>
{/if}

<FilaAjuste id="limpiar-tmdb" titulo="Limpiar las imágenes de TMDB guardadas" ayuda="Borra los logos y fondos guardados; se vuelven a pedir al abrir cada serie.">
  <button id="limpiar-tmdb" onclick={() => tareas.limpiarTmdb()} disabled={tareas.ocupado}>Limpiar</button>
</FilaAjuste>

<FilaAjuste id="espera" titulo="Espera de conexión" ayuda="Cuánto se espera la respuesta de la fuente antes de darla por caída. Con una conexión lenta, sube el tiempo.">
  <select id="espera" value={String(ajustes.espera)} onchange={(e) => cambiarEspera(Number(e.currentTarget.value))}>
    {#each ESPERAS_CONEXION as e, i (e.segundos)}<option value={String(i)}>{e.nombre}</option>{/each}
  </select>
</FilaAjuste>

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

<FilaAjuste
  id="registros"
  titulo="Registro de errores"
  ayuda={`Si algo falla, el detalle queda anotado en un archivo de texto${funciones.carpetas ? ' en esta carpeta' : ''}. No guarda tokens ni claves.`}
>
  {#if funciones.carpetas}
    <button id="registros" onclick={() => tareas.abrirRegistros()}>Abrir carpeta</button>
  {:else}
    <button id="registros" onclick={() => tareas.guardarRegistro()} disabled={tareas.ocupado}>Guardar…</button>
  {/if}
</FilaAjuste>

{#if tareas.mensaje}
  <p class="mensaje" role={tareas.falloMensaje ? 'alert' : 'status'} class:error={tareas.falloMensaje} use:aLaVista>{tareas.mensaje}</p>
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
