<script lang="ts">
  import type { Snippet } from 'svelte';

  /**
   * Una fila de Ajustes en el móvil: toda ella es el botón o el interruptor. Bajo el título va el valor actual. Con `activo` es un
   * interruptor; con `abre`, lleva a otra página.
   */
  let {
    titulo,
    valor = '',
    icono,
    abre = false,
    activo,
    alCambiar,
    alPulsar,
    menu = false,
    deshabilitada = false,
    children,
  }: {
    titulo: string;
    valor?: string;
    /** El trazo del icono, en una caja de 24 × 24. */
    icono?: string;
    abre?: boolean;
    activo?: boolean;
    alCambiar?: (activo: boolean) => void;
    alPulsar?: () => void;
    /** Al pulsarla sale una hoja con opciones. */
    menu?: boolean;
    deshabilitada?: boolean;
    /** Algo que enseñar a la derecha (la muestra de color). */
    children?: Snippet;
  } = $props();

  const id = $props.id();
</script>

{#snippet cuerpo()}
  {#if icono}<svg class="icono" viewBox="0 0 24 24" aria-hidden="true"><path d={icono} /></svg>{/if}
  <span class="texto">
    <span class="titulo" id="{id}-titulo">{titulo}</span>
    {#if valor}<span class="valor" id="{id}-valor">{valor}</span>{/if}
  </span>
{/snippet}

{#if activo !== undefined}
  <label class="fila">
    {@render cuerpo()}
    <input
      class="interruptor"
      type="checkbox"
      role="switch"
      checked={activo}
      disabled={deshabilitada}
      aria-labelledby="{id}-titulo"
      aria-describedby={valor ? `${id}-valor` : undefined}
      onchange={(e) => alCambiar?.(e.currentTarget.checked)}
    />
  </label>
{:else}
  <button
    class="fila"
    disabled={deshabilitada}
    aria-labelledby="{id}-titulo"
    aria-describedby={valor ? `${id}-valor` : undefined}
    aria-haspopup={menu ? 'menu' : undefined}
    onclick={alPulsar}
  >
    {@render cuerpo()}
    {@render children?.()}
    {#if abre}<svg class="flecha" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5l7 7-7 7" /></svg>{/if}
  </button>
{/if}

<style>
  .fila {
    display: flex;
    align-items: center;
    gap: 16px;
    box-sizing: border-box;
    width: 100%;
    min-height: 60px;
    margin: 0 0 8px;
    padding: 10px 16px;
    border: 0;
    border-radius: var(--radio);
    background: var(--relleno-hover);
    color: var(--texto);
    text-align: left;
    cursor: pointer;
  }
  .fila:active:not(:disabled) {
    background: var(--relleno-activo);
  }
  .texto {
    flex: 1;
    min-width: 0;
  }
  .titulo,
  .valor {
    display: block;
    overflow-wrap: anywhere;
  }
  .titulo {
    font-weight: 600;
    line-height: 1.35;
  }
  .valor {
    margin-top: 2px;
    color: var(--texto-suave);
    font-size: 0.875rem;
    font-weight: 400;
    line-height: 1.4;
  }
  .icono,
  .flecha {
    flex: none;
    width: 24px;
    height: 24px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .flecha {
    width: 20px;
    height: 20px;
    color: var(--texto-suave);
  }
  .fila .interruptor {
    appearance: none;
    position: relative;
    flex: none;
    width: 48px;
    height: 28px;
    margin: 0;
    border-radius: 14px;
    background: var(--anillo);
    transition: background 150ms;
  }
  .interruptor::after {
    content: '';
    position: absolute;
    top: 3px;
    left: 3px;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: #fff;
    transition: transform 150ms;
  }
  .fila .interruptor:checked {
    background: var(--acento);
  }
  .interruptor:checked::after {
    transform: translateX(20px);
    background: var(--sobre-acento);
  }
  @media (prefers-reduced-motion: reduce) {
    .interruptor,
    .interruptor::after {
      transition: none;
    }
  }
</style>
