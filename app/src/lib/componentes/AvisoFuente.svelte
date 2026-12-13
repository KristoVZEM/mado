<script lang="ts">
  import { actualizacion, buscarActualizacion } from '../actualizacion.svelte.ts';
  import { AL_DIA } from '../actualizacion.ts';
  import { fuente, reintentarFuente } from '../fuente.svelte.ts';
  import { textoAvisoFuente } from '../fuente.ts';

  /** Respuesta de «Buscar versión nueva»; si hay versión, ya la anuncia su propia tarjeta. */
  let notaVersion = $state('');

  async function buscarVersion() {
    notaVersion = '';
    await buscarActualizacion(true);
    if (actualizacion.estado === 'disponible') return;
    notaVersion = actualizacion.mensaje === AL_DIA ? 'Aún no hay versión nueva.' : actualizacion.mensaje;
  }

  const texto = $derived(fuente.causa ? textoAvisoFuente(fuente.causa) : null);
</script>

<!-- Tarjeta de la pila de avisos del armazón (estilo `.tarjeta-aviso` en app.css). -->
{#if texto && !fuente.descartado}
  <div class="tarjeta-aviso" role="alert">
    <div class="cuerpo">
      <strong>{texto.titulo}</strong>
      <span class="detalle">{texto.detalle}</span>
      {#if fuente.causa === 'cambio' && notaVersion}<span class="detalle">{notaVersion}</span>{/if}
    </div>
    <button class="cerrar" onclick={() => (fuente.descartado = true)} aria-label="Cerrar el aviso">×</button>
    <div class="acciones">
      {#if fuente.causa === 'cambio'}
        <!-- Reintentar no arregla un cambio de formato; cualquier acierto posterior de la fuente quita el aviso solo. -->
        <button onclick={buscarVersion} disabled={actualizacion.estado === 'comprobando'}>
          {actualizacion.estado === 'comprobando' ? 'Buscando…' : 'Buscar versión nueva'}
        </button>
      {:else}
        <button onclick={reintentarFuente} disabled={fuente.probando}>{fuente.probando ? 'Probando…' : 'Reintentar'}</button>
      {/if}
    </div>
  </div>
{/if}
