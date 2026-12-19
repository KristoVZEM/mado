<script lang="ts">
  import { avisoDeCola, avisoTerminadas } from '../avisosDescargas.ts';
  import { terminadas } from '../avisosDescargasApp.svelte.ts';
  import { colaDescargas } from '../descargas.svelte.ts';
  import { irASeccion, nav } from '../navegacion.svelte.ts';

  // Tarjetas de la pila de avisos del armazón: la cola parada (bloqueo, disco, carpeta) y la racha terminada.
  const motivo = $derived(colaDescargas.estado.motivoCola);
  const cola = $derived(avisoDeCola(motivo));
  /** El motivo cuya tarjeta se cerró: uno nuevo vuelve a avisar. */
  let descartado = $state<string | null>(null);
  const fin = $derived(terminadas.n !== null ? avisoTerminadas(terminadas.n) : null);
  const enDescargas = $derived(nav.seccion === 'descargas' && !nav.superior);

  function ver() {
    terminadas.n = null;
    irASeccion('descargas');
  }
</script>

{#if cola && descartado !== motivo && !enDescargas}
  <div class="tarjeta-aviso" role="alert">
    <div class="cuerpo">
      <strong>{cola.titulo}</strong>
      <span class="detalle">{cola.detalle}</span>
    </div>
    <button class="cerrar" onclick={() => (descartado = motivo)} aria-label="Cerrar el aviso">×</button>
    <div class="acciones"><button onclick={ver}>Ver descargas</button></div>
  </div>
{/if}

{#if fin}
  <div class="tarjeta-aviso" role="status">
    <div class="cuerpo">
      <strong>{fin.titulo}</strong>
      <span class="detalle">{fin.detalle}</span>
    </div>
    <button class="cerrar" onclick={() => (terminadas.n = null)} aria-label="Cerrar el aviso">×</button>
    {#if !enDescargas}<div class="acciones"><button onclick={ver}>Ver descargas</button></div>{/if}
  </div>
{/if}
