<script lang="ts">
  import type { Activa, FilaDescarga } from '../descargas.ts';
  import { esLaActiva, porcentaje, textoMotivo, textoTamano } from '../descargasVista.ts';

  /** Icono redondo sin texto con el estado de descarga de un episodio; el detalle va en el tooltip. Sin fila, nada. */
  let { fila, activa = null }: { fila: FilaDescarga | undefined; activa?: Activa | null } = $props();

  // La del evento de la cola manda: la tabla puede seguir en `pendiente` mientras se resuelve el episodio.
  const esActiva = $derived(fila !== undefined && fila.estado !== 'completa' && fila.estado !== 'error' && esLaActiva(fila, activa));
  const pct = $derived(esActiva && activa ? porcentaje(activa) : null);
  const tipo = $derived.by<'descargado' | 'bajando' | 'cola' | 'problema' | null>(() => {
    if (!fila) return null;
    if (fila.estado === 'error' || (fila.estado === 'completa' && fila.falta === true)) return 'problema';
    if (fila.estado === 'completa') return 'descargado';
    if (fila.estado === 'descargando' || esActiva) return 'bajando';
    return 'cola';
  });
  const texto = $derived.by(() => {
    if (!fila) return '';
    if (fila.estado === 'completa') {
      return fila.falta === true ? 'Falta el archivo descargado' : `Descargado · ${fila.idioma} · ${textoTamano(fila.bytes)}`;
    }
    if (fila.estado === 'error') return fila.motivo ? textoMotivo(fila.motivo).detalle : 'No se pudo descargar';
    if (fila.estado === 'descargando' || esActiva) return pct === null ? 'Descargando' : `Descargando · ${pct} %`;
    return fila.estado === 'pausada' ? 'Descarga en pausa' : 'En cola para descargar';
  });
  /** Perímetro de un círculo de radio 8. */
  const PERIMETRO = 2 * Math.PI * 8;
</script>

{#if tipo}
  <span class="estado-descarga {tipo}" role="img" aria-label={texto} title={texto} data-tipo={tipo}>
    <svg viewBox="0 0 24 24" aria-hidden="true">
      {#if tipo === 'descargado'}
        <path d="M12 6v9M8 11l4 4 4-4M7 18h10" />
      {:else if tipo === 'bajando'}
        <circle class="pista" cx="12" cy="12" r="8" />
        <circle class="avance" cx="12" cy="12" r="8" stroke-dasharray="{((pct ?? 0) / 100) * PERIMETRO} {PERIMETRO}" />
      {:else if tipo === 'cola'}
        <circle cx="12" cy="12" r="7" />
        <path d="M12 8v4l3 2" />
      {:else}
        <path d="M12 5l8 14H4z" />
        <path d="M12 10v4M12 17v.01" />
      {/if}
    </svg>
  </span>
{/if}

<style>
  .estado-descarga {
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    background: rgb(0 0 0 / 0.72);
  }
  svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: #fff;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .bajando svg {
    transform: rotate(-90deg);
  }
  .pista {
    stroke: rgb(255 255 255 / 0.25);
  }
  .avance {
    stroke: var(--acento);
    stroke-width: 3;
  }
  .problema svg {
    stroke: #ffb4b4;
  }
</style>
