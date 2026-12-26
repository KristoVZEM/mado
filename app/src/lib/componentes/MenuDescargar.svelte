<script lang="ts">
  import { encolarDescargas, type IdiomaDescarga } from '../descargas.ts';
  import { textoDeError } from '../errores.ts';
  import { estimar, lote } from '../lotesDescarga.ts';

  /**
   * «Descargar ▾» de la barra de episodios: «Todo» (lo que falta) o «Desde N» (ese y los posteriores), con el número de
   * episodios y un tope de tamaño, el idioma y el botón que los pone en la cola.
   */
  let {
    serie,
    numeros,
    yaEstan,
    idioma: idiomaInicial,
    duracionMin,
  }: {
    serie: { aid: number; slug: string; titulo: string };
    /** Episodios disponibles, de menor a mayor. */
    numeros: readonly number[];
    /** Episodios que ya tienen fila (descargados o en cola). */
    yaEstan: ReadonlySet<number>;
    idioma: IdiomaDescarga;
    duracionMin: number | null | undefined;
  } = $props();

  let abierto = $state(false);
  let modo = $state<'todo' | 'desde'>('todo');
  let desde = $state<number | null>(null);
  let idioma = $state<IdiomaDescarga>('SUB');
  let enviando = $state(false);
  let mensaje = $state('');
  let error = $state('');
  /** Rust dijo que la serie ya tiene descargas en el otro idioma: la segunda pulsación las reemplaza. */
  let pideReemplazar = $state(false);
  let caja = $state<HTMLElement | null>(null);

  const primeroQueFalta = $derived(numeros.find((n) => !yaEstan.has(n)) ?? numeros[0] ?? 1);
  const todo = $derived(lote(numeros, yaEstan, null));
  const desdeN = $derived(lote(numeros, yaEstan, desde ?? primeroQueFalta));
  const elegidos = $derived(modo === 'todo' ? todo : desdeN);
  const otro = $derived<IdiomaDescarga>(idioma === 'SUB' ? 'DUB' : 'SUB');

  function etiqueta(n: number): string {
    const tam = estimar(n, duracionMin);
    return tam ? `${n} ep · ${tam}` : `${n} ep`;
  }

  function alternar() {
    abierto = !abierto;
    if (abierto) {
      idioma = idiomaInicial;
      desde = primeroQueFalta;
      error = '';
      mensaje = '';
      pideReemplazar = false;
    }
  }

  async function descargar(reemplazar = false) {
    if (elegidos.length === 0 || enviando) return;
    enviando = true;
    error = '';
    try {
      const n = await encolarDescargas(serie, elegidos, idioma, reemplazar);
      mensaje = n === 0 ? 'Ya estaban en la cola' : `${n} ep en la cola`;
      abierto = false;
      pideReemplazar = false;
    } catch (e) {
      if (e === 'otro_idioma') pideReemplazar = true;
      else if (e === 'sin_carpeta') error = 'No se encuentra la carpeta de descargas.';
      else error = textoDeError(e);
    } finally {
      enviando = false;
    }
  }

  function clicFuera(e: MouseEvent) {
    if (abierto && caja && !caja.contains(e.target as Node)) abierto = false;
  }

  function tecla(e: KeyboardEvent) {
    if (abierto && e.key === 'Escape') {
      e.stopPropagation();
      abierto = false;
    }
  }
</script>

<svelte:window onclick={clicFuera} onkeydown={tecla} />

<div class="menu-descargar" bind:this={caja}>
  <button aria-haspopup="dialog" aria-expanded={abierto} onclick={alternar} disabled={numeros.length === 0}>Descargar ▾</button>
  <span class="estado" role="status">{mensaje}</span>
  {#if abierto}
    <div class="panel" role="dialog" aria-label="Descargar episodios">
      <button class="opcion" aria-pressed={modo === 'todo'} onclick={() => (modo = 'todo')}>
        <span>Todo</span><span class="detalle">{etiqueta(todo.length)}</span>
      </button>
      <div class={['opcion desde', { activa: modo === 'desde' }]}>
        <button class="elegir" aria-pressed={modo === 'desde'} onclick={() => (modo = 'desde')}>Desde</button>
        <input
          type="number"
          aria-label="Desde el episodio"
          min={numeros[0]}
          max={numeros.at(-1)}
          value={desde ?? primeroQueFalta}
          onfocus={() => (modo = 'desde')}
          oninput={(e) => {
            const v = Number(e.currentTarget.value);
            modo = 'desde';
            if (Number.isFinite(v)) desde = v;
          }}
        />
        <span class="detalle">{etiqueta(desdeN.length)}</span>
      </div>
      <div class="idioma" role="group" aria-label="Idioma">
        {#each ['SUB', 'DUB'] as const as i (i)}
          <button aria-pressed={idioma === i} onclick={() => ((idioma = i), (pideReemplazar = false))}>{i}</button>
        {/each}
      </div>
      {#if pideReemplazar}
        <p class="aviso">Ya hay episodios en {otro}. ¿Reemplazarlos?</p>
        <button class="principal" disabled={enviando} onclick={() => descargar(true)}>Reemplazar</button>
      {:else}
        <button class="principal" disabled={enviando || elegidos.length === 0} onclick={() => descargar()}>Descargar</button>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .menu-descargar {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .estado {
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  .panel {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 30;
    display: grid;
    gap: 8px;
    min-width: 260px;
    padding: 10px;
    background: var(--superficie);
    border: 1px solid var(--borde);
    border-radius: var(--radio-grande);
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.35);
  }
  .opcion {
    display: flex;
    align-items: center;
    gap: 8px;
    justify-content: space-between;
  }
  .opcion[aria-pressed='true'],
  .opcion.activa,
  .idioma button[aria-pressed='true'] {
    border-color: var(--texto);
  }
  .desde {
    padding: 4px 6px;
    border: 1px solid var(--borde-control);
    border-radius: var(--radio-control);
  }
  .desde .elegir {
    min-height: 0;
    padding: 2px 6px;
    border: 0;
    background: none;
  }
  .desde input {
    width: 70px;
    min-height: 30px;
    padding: 2px 6px;
    border: 1px solid var(--borde-control);
    border-radius: var(--radio-control);
    background: var(--relleno);
    color: inherit;
  }
  .detalle {
    color: var(--texto-suave);
    font-size: 0.85rem;
    white-space: nowrap;
  }
  .idioma {
    display: flex;
    gap: 6px;
  }
  .idioma button {
    flex: 1;
  }
  .aviso,
  .error {
    margin: 0;
    font-size: 0.875rem;
  }
</style>
