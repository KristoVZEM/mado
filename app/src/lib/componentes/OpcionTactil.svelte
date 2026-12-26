<script lang="ts" generics="T extends string | number">
  import { tick } from 'svelte';
  import FilaTactil from './FilaTactil.svelte';
  import Menu from './Menu.svelte';

  /** Una fila de Ajustes que enseña lo elegido y, al tocarla, saca una hoja con las opciones. */
  let {
    titulo,
    opciones,
    elegida,
    alElegir,
    valor,
    nota,
    icono,
    deshabilitada = false,
  }: {
    titulo: string;
    opciones: readonly { valor: T; nombre: string; color?: string }[];
    /** Sin elegida, cada opción es una acción (restaurar una copia de la lista). */
    elegida?: T;
    alElegir: (valor: T) => void;
    /** Lo que se lee bajo el título; si falta, el nombre de la elegida. */
    valor?: string;
    /** Una frase bajo el título de la hoja, para lo que la opción no explica sola. */
    nota?: string;
    icono?: string;
    deshabilitada?: boolean;
  } = $props();

  let abierto = $state(false);
  let lista = $state<HTMLElement | null>(null);
  const actual = $derived(opciones.find((o) => o.valor === elegida));

  // En una lista larga, la elegida puede quedar fuera de la vista. Espera a que Menu abra la hoja y ponga el foco.
  $effect(() => {
    const nodo = lista;
    if (nodo) void tick().then(() => nodo.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  });

  function elegir(v: T) {
    abierto = false;
    alElegir(v);
  }
</script>

<div class="ancla">
  <FilaTactil {titulo} valor={valor ?? actual?.nombre ?? ''} {icono} {deshabilitada} menu alPulsar={() => (abierto = true)}>
    {#if actual?.color}<span class="muestra" style:background={actual.color}></span>{/if}
  </FilaTactil>
  <Menu {abierto} etiqueta={titulo} alCerrar={() => (abierto = false)}>
    {#if nota}<p class="nota">{nota}</p>{/if}
    <div class="lista" role="none" bind:this={lista}>
      {#each opciones as o (o.valor)}
        <button
          role={elegida === undefined ? 'menuitem' : 'menuitemradio'}
          aria-checked={elegida === undefined ? undefined : o.valor === elegida}
          onclick={() => elegir(o.valor)}
        >
          {#if elegida !== undefined}
            <svg class="marca-menu" viewBox="0 0 24 24" aria-hidden="true">
              {#if o.valor === elegida}<path d="M5 12.5l4.5 4.5L19 7.5" />{/if}
            </svg>
          {/if}
          {#if o.color}<span class="muestra" style:background={o.color}></span>{/if}
          {o.nombre}
        </button>
      {/each}
    </div>
  </Menu>
</div>

<style>
  .ancla {
    position: relative;
  }
  .lista {
    display: grid;
  }
  .nota {
    margin: 0;
    padding: 0 14px 10px;
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  .muestra {
    flex: none;
    width: 24px;
    height: 24px;
    border-radius: 50%;
  }
</style>
