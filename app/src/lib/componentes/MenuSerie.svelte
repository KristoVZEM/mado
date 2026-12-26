<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import Menu from './Menu.svelte';
  import { ESTADOS } from '../biblioteca.ts';
  import { crearConfirmacion } from '../confirmar.ts';
  import { textoPrincipal, type Principal } from '../episodiosFicha.ts';

  let {
    titulo,
    estado,
    favorito,
    abierto,
    alAbrir,
    alCerrar,
    cargarPrincipal,
    alReproducir,
    alCambiarEstado,
    alAlternarFavorito,
    alQuitar,
    ocupado = false,
    otraAbriendose = false,
    descargas,
  }: {
    titulo: string;
    estado: number | null;
    favorito: boolean;
    abierto: boolean;
    alAbrir: () => void;
    alCerrar: () => void;
    cargarPrincipal: () => Promise<Principal | null>;
    alReproducir: (numero: number) => void;
    alCambiarEstado: (estado: number) => void;
    alAlternarFavorito: () => void;
    alQuitar: () => void;
    /** Hay algo en curso con esta serie (abriendo un episodio o guardando): las acciones no responden. */
    ocupado?: boolean;
    /** Se está abriendo otra serie: solo «Continuar» queda inerte (la Biblioteca abre una cada vez). */
    otraAbriendose?: boolean;
    /**
     * Acciones de descarga. `faltan` se pide al abrir: cuántos episodios encolaría «Descargar todo» (`null` si la serie
     * no tiene su lista guardada). `tiene`: hay algo descargado o en cola, y se ofrece borrarlo.
     */
    descargas?: {
      faltan: () => Promise<number | null>;
      tiene: boolean;
      alDescargarTodo: () => void;
      alBorrar: () => void;
    };
  } = $props();

  /** `undefined` mientras se calcula. */
  let faltan = $state<number | null | undefined>(undefined);
  $effect(() => {
    if (!abierto || !descargas) return;
    let vigente = true;
    faltan = undefined;
    descargas.faltan().then(
      (n) => {
        if (vigente) faltan = n;
      },
      (e) => {
        console.error('menú de la serie: no se pudo calcular lo que falta por descargar', e);
        if (vigente) faltan = null;
      },
    );
    return () => {
      vigente = false;
    };
  });
  const tituloDescargar = $derived(
    faltan === null ? 'Abre la serie para cargar sus episodios' : faltan === 0 ? 'Ya está todo descargado o en cola' : undefined,
  );

  let pidiendoBorrar = $state(false);
  const confirmarBorrar = crearConfirmacion<true>((p) => (pidiendoBorrar = p !== null));
  onDestroy(() => confirmarBorrar.cancelar());

  function borrarDescargas() {
    if (ocupado || !descargas) return;
    if (confirmarBorrar.pedir(true)) descargas.alBorrar();
  }

  let boton = $state<HTMLButtonElement | null>(null);
  let ancla = $state<HTMLElement | null>(null);
  let botonPrincipal = $state<HTMLButtonElement | null>(null);
  /** `undefined` mientras se calcula; `null` si no hay nada que ofrecer (o falló). */
  let principal = $state<Principal | null | undefined>(undefined);

  /** Fija el episodio. Si «Continuar» desaparece con el foco dentro, el foco pasa al primer ítem que queda, no a `body`. */
  async function fijarPrincipal(p: Principal | null) {
    const teniaFoco = p === null && botonPrincipal !== null && document.activeElement === botonPrincipal;
    principal = p;
    if (!teniaFoco) return;
    await tick();
    ancla?.querySelector<HTMLElement>('[role="menu"] button:not(:disabled)')?.focus();
  }

  // Se calcula cada vez que se abre: entre una apertura y otra pudo verse un episodio.
  $effect(() => {
    if (!abierto) return;
    let vigente = true;
    principal = undefined;
    cargarPrincipal().then(
      (p) => {
        if (vigente) void fijarPrincipal(p);
      },
      (e) => {
        console.error('menú de la serie: no se pudo calcular el episodio', e);
        if (vigente) void fijarPrincipal(null);
      },
    );
    return () => {
      vigente = false;
    };
  });

  let pidiendoQuitar = $state(false);
  const confirmarQuitar = crearConfirmacion<true>((p) => (pidiendoQuitar = p !== null));
  onDestroy(() => confirmarQuitar.cancelar());

  function quitar() {
    if (ocupado) return;
    if (confirmarQuitar.pedir(true)) alQuitar();
  }

  /** Un ítem «ocupado» sigue siendo enfocable (el menú abre con el foco dentro) pero no hace nada. */
  const si = (accion: () => void) => () => {
    if (!ocupado) accion();
  };

  /** Esc cierra el menú (lo hace `Menu`); el foco vuelve al «⋯» para no perderse. */
  function tecla(e: KeyboardEvent) {
    if (e.key === 'Escape' && abierto) queueMicrotask(() => boton?.focus());
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="ancla" onkeydown={tecla} bind:this={ancla}>
  <button
    bind:this={boton}
    class="mas"
    aria-haspopup="menu"
    aria-expanded={abierto}
    aria-label={`Opciones de ${titulo}`}
    title="Opciones"
    onclick={() => (abierto ? alCerrar() : alAbrir())}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="5" cy="12" r="2" /><circle cx="12" cy="12" r="2" /><circle cx="19" cy="12" r="2" /></svg>
  </button>
  <Menu {abierto} derecha etiqueta={`Opciones de ${titulo}`} {alCerrar}>
    {#if principal !== null}
      <!-- Un solo botón en carga y listo: el foco que el menú le da al abrir no se pierde al llegar el episodio. -->
      <button
        bind:this={botonPrincipal}
        role="menuitem"
        aria-disabled={ocupado || otraAbriendose || principal === undefined}
        onclick={si(() => !otraAbriendose && principal && alReproducir(principal.numero))}
      >
        ▶ {principal ? textoPrincipal(principal) : 'Continuar'}
      </button>
    {/if}
    <hr />
    {#each ESTADOS as e (e.valor)}
      <button role="menuitemradio" aria-checked={estado === e.valor} aria-disabled={ocupado} onclick={si(() => alCambiarEstado(e.valor))}>
        <svg class="marca-menu" viewBox="0 0 24 24" aria-hidden="true">
          {#if estado === e.valor}<path d="M5 12.5l4.5 4.5L19 7.5" />{/if}
        </svg>
        {e.nombre}
      </button>
    {/each}
    <hr />
    <button role="menuitem" aria-disabled={ocupado} onclick={si(alAlternarFavorito)}>{favorito ? '★ Quitar de favoritos' : '☆ Añadir a favoritos'}</button>
    {#if descargas}
      <hr />
      <button
        role="menuitem"
        aria-disabled={ocupado || !faltan}
        title={tituloDescargar}
        onclick={si(() => faltan && descargas.alDescargarTodo())}
      >
        ⤓ Descargar todo{faltan ? ` (${faltan} ep)` : ''}
      </button>
      {#if descargas.tiene}
        <button role="menuitem" class="peligro" aria-disabled={ocupado} onclick={borrarDescargas}>
          {pidiendoBorrar ? '¿Borrar? Pulsa otra vez' : 'Borrar descargas'}
        </button>
      {/if}
    {/if}
    {#if estado !== null}
      <button role="menuitem" class="peligro" aria-disabled={ocupado} onclick={quitar}>
        {pidiendoQuitar ? '¿Quitar? Pulsa otra vez' : 'Quitar de la biblioteca'}
      </button>
    {/if}
  </Menu>
</div>

<style>
  .ancla {
    position: relative;
  }
  .mas {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    border: 1px solid var(--borde-control);
    border-radius: var(--radio-control);
    background: rgb(var(--fondo-rgb) / 0.8);
    color: var(--texto);
  }
  .mas:hover:not(:disabled) {
    background: var(--superficie);
  }
  .mas svg {
    width: 16px;
    fill: currentColor;
  }
  hr {
    margin: 4px 0;
    border: 0;
    border-top: 1px solid var(--borde);
  }
  :global([data-tactil]) .mas {
    width: 48px;
    height: 48px;
  }
  /* Suelto sobre el póster, sin recuadro: la sombra lo separa de la imagen. */
  :global([data-movil]) .mas,
  :global([data-movil]) .mas:hover:not(:disabled) {
    border: 0;
    background: none;
    color: #fff;
    filter: drop-shadow(0 0 3px rgb(0 0 0 / 0.9)) drop-shadow(0 1px 2px rgb(0 0 0 / 0.8));
  }
  :global([data-movil]) .mas svg {
    width: 20px;
    transform: rotate(90deg);
  }
  .ancla :global(.peligro) {
    color: var(--error);
  }
  .ancla :global(button[aria-disabled='true']),
  .ancla :global(button[aria-disabled='true']:hover) {
    background: none;
    opacity: 0.5;
    cursor: default;
  }
</style>
