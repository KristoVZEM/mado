<script lang="ts">
  import { actualizacion, buscarActualizacion } from '../actualizacion.svelte.ts';
  import { AL_DIA } from '../actualizacion.ts';
  import { fuente, reintentarFuente } from '../fuente.svelte.ts';
  import { textoAvisoFuente } from '../fuente.ts';

  /** Respuesta de «Buscar versión nueva»; si hay versión, ya la anuncia su propio aviso. */
  let notaVersion = $state('');

  async function buscarVersion() {
    notaVersion = '';
    await buscarActualizacion(true);
    if (actualizacion.estado === 'disponible') return;
    notaVersion = actualizacion.mensaje === AL_DIA ? 'Aún no hay versión nueva.' : actualizacion.mensaje;
  }

  const texto = $derived(fuente.causa ? textoAvisoFuente(fuente.causa) : null);
</script>

<!-- Tarjeta flotante en la esquina: avisa sin empujar ni tapar la pantalla, que sigue funcionando con lo guardado. -->
{#if texto && !fuente.descartado}
  <div class="aviso-fuente" role="alert">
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

<style>
  .aviso-fuente {
    position: fixed;
    right: 24px;
    bottom: 24px;
    /* Por encima del contenido y de la cabecera; por debajo de los menús desplegables (30). */
    z-index: 25;
    width: min(340px, calc(100vw - 32px));
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 10px 8px;
    padding: 14px 14px 12px 16px;
    background: var(--superficie);
    border: 1px solid var(--borde);
    border-left: 3px solid var(--acento);
    border-radius: var(--radio-grande);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.35);
    animation: entrar 200ms ease-out;
  }
  .cuerpo {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .detalle {
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  .cerrar {
    align-self: start;
    min-height: 0;
    padding: 0 6px;
    border: 0;
    background: none;
    color: var(--texto-suave);
    font-size: 1.125rem;
    line-height: 1;
  }
  .cerrar:hover {
    color: var(--texto);
  }
  .acciones {
    grid-column: 1 / -1;
    display: flex;
    justify-content: flex-end;
  }
  @keyframes entrar {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .aviso-fuente {
      animation: none;
    }
  }
</style>
