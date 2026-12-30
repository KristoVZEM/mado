<script lang="ts" module>
  import type { ProgresoEp } from '../episodiosFicha.ts';

  export interface DatosEpisodios {
    vistos: number[];
    progresos: ProgresoEp[];
    /** Duración típica de un episodio según AniList, en minutos. */
    duracionMedia: number | null;
  }
</script>

<script lang="ts">
  import { fraccionVista } from '../continuar.ts';
  import { minutosDe, textoQuedan } from '../episodiosFicha.ts';
  import { etiquetaPagina, paginaDe, paginar, seMuestraPaginador } from '../paginasEpisodios.ts';
  import Portada from './Portada.svelte';

  /** Los episodios de la serie dentro del panel lateral del Reproductor, por páginas y con el actual a la vista. */
  let {
    aid,
    titulo,
    numeros,
    numero,
    difuminar,
    datos,
    alElegir,
  }: {
    aid: number;
    titulo: string;
    numeros: number[];
    /** El que se está viendo. */
    numero: number;
    /** Difuminar la captura de los que no se han visto ni empezado, como en la ficha. */
    difuminar: boolean;
    /** `null` mientras se leen: la lista ya se puede usar. */
    datos: DatosEpisodios | null;
    alElegir: (numero: number) => void;
  } = $props();

  let elegida = $state<number | null>(null);
  const paginas = $derived(paginar(numeros));
  const pagina = $derived(elegida ?? Math.max(0, paginaDe(numeros, numero)));
  const vistos = $derived(new Set(datos?.vistos));
  const progresos = $derived(new Map(datos?.progresos.map((p) => [p.numero, p])));

  function estadoDe(n: number): string {
    if (n === numero) return 'Viendo ahora';
    if (vistos.has(n)) return 'Visto';
    const p = progresos.get(n);
    const quedan = p && textoQuedan(p.posicionS, p.duracionS);
    if (quedan) return quedan;
    const minutos = minutosDe(p, datos?.duracionMedia);
    return minutos ? `${minutos} min` : '';
  }

  /** El actual, centrado al abrir. Solo mueve el panel: el resto de la pantalla no se desplaza. */
  function aLaVista(nodo: HTMLElement) {
    if (nodo.getAttribute('aria-checked') === 'true') nodo.scrollIntoView({ block: 'center' });
  }
</script>

{#if seMuestraPaginador(numeros.length)}
  <div class="paginador" role="group" aria-label="Páginas de episodios">
    <button aria-label="Página anterior" disabled={pagina === 0} onclick={() => (elegida = pagina - 1)}>‹</button>
    <span>{etiquetaPagina(paginas[pagina] ?? [])}</span>
    <button aria-label="Página siguiente" disabled={pagina >= paginas.length - 1} onclick={() => (elegida = pagina + 1)}>›</button>
  </div>
{/if}
<!-- La fuente puede traer números repetidos: la clave lleva la posición para no chocar. -->
{#each paginas[pagina] ?? [] as n, i (`${n}:${i}`)}
  {const p = $derived(progresos.get(n))}
  {const fraccion = $derived(vistos.has(n) ? 1 : p ? fraccionVista(p.posicionS, p.duracionS) : null)}
  <button class="episodio" role="menuitemradio" aria-checked={n === numero} onclick={() => alElegir(n)} {@attach aLaVista}>
    <!-- Hasta saber cuáles se han visto se difuminan todos: es peor enseñar de más un instante. -->
    <span class="captura" data-difuminada={difuminar && n !== numero && !vistos.has(n) && !p ? '' : undefined}>
      <Portada {aid} {titulo} numero={n} />
      {#if fraccion !== null}<progress value={fraccion} max="1" aria-hidden="true"></progress>{/if}
    </span>
    <span class="texto"><strong>Episodio {n}</strong> <small>{estadoDe(n)}</small></span>
  </button>
{/each}

<style>
  .paginador {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-bottom: 8px;
    font-variant-numeric: tabular-nums;
  }
  .paginador button {
    min-width: 48px;
    min-height: 48px;
    padding: 0;
    border: 0;
    background: none;
    font-size: 1.5rem;
  }
  .episodio {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    padding: 6px;
    border: 0;
    border-radius: 10px;
    background: none;
    text-align: left;
  }
  .episodio[aria-checked='true'] {
    background: rgb(255 255 255 / 0.12);
  }
  .captura {
    position: relative;
    flex: none;
    width: 112px;
    overflow: hidden;
    border-radius: var(--radio);
  }
  /* El zoom esconde el borde claro que deja el desenfoque. */
  .captura[data-difuminada] :global(img) {
    filter: blur(6px);
    transform: scale(1.06);
  }
  progress {
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    width: 100%;
    height: 4px;
    appearance: none;
    border: 0;
    background: #364153;
  }
  progress::-webkit-progress-bar {
    background: #364153;
  }
  progress::-webkit-progress-value {
    background: var(--acento);
  }
  .texto {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  small {
    color: #c4c4c4;
    font-size: 0.875rem;
    font-weight: 400;
  }
</style>
