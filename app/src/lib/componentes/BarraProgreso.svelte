<script lang="ts">
  import { formatearTiempo, tiempoEnPosicion } from '../saltos.ts';

  /** Barra de posición del Reproductor: se pulsa o se arrastra, y el salto se aplica al soltar. */
  let {
    posicion,
    duracion,
    almacenado,
    alSaltar,
    arrastrando = $bindable(false),
    tactil = false,
  }: {
    posicion: number;
    duracion: number;
    /** Fracción ya descargada, de 0 a 1. */
    almacenado: number;
    alSaltar: (segundos: number) => void;
    arrastrando?: boolean;
    /** Más alta y con un tirador, para el dedo. */
    tactil?: boolean;
  } = $props();

  let pista = $state<HTMLElement>();
  /** Con el cursor sobre la barra: x en píxeles desde su borde izquierdo y segundo que señala. */
  let cursor = $state<{ x: number; t: number } | null>(null);
  /** Mientras se arrastra sobre la barra: segundo señalado (se aplica al soltar). */
  let arrastre = $state<number | null>(null);

  const mostrado = $derived(arrastre ?? posicion);
  const fraccion = $derived(duracion > 0 ? Math.min(1, mostrado / duracion) : 0);

  /** Segundo que señala un evento de puntero sobre la barra de progreso. */
  function tiempoDe(e: PointerEvent): { x: number; t: number } | null {
    if (!pista) return null;
    const caja = pista.getBoundingClientRect();
    return {
      x: Math.min(caja.width, Math.max(0, e.clientX - caja.left)),
      t: tiempoEnPosicion(e.clientX, caja.left, caja.width, duracion),
    };
  }

  function entrar(e: PointerEvent) {
    if (e.button !== 0 || !pista || duracion <= 0) return;
    pista.setPointerCapture(e.pointerId);
    const p = tiempoDe(e);
    if (!p) return;
    arrastre = p.t;
    arrastrando = true;
    if (tactil) cursor = p;
  }

  function mover(e: PointerEvent) {
    const p = tiempoDe(e);
    if (!p) return;
    cursor = p;
    if (arrastre !== null) arrastre = p.t;
  }

  function dejar() {
    arrastre = null;
    arrastrando = false;
    if (tactil) cursor = null;
  }

  /** Vale el punto donde se levanta el dedo: en un gesto rápido, el último movimiento se queda atrás. */
  function soltar(e: PointerEvent) {
    if (arrastre === null) return;
    const destino = tiempoDe(e)?.t ?? arrastre;
    dejar();
    alSaltar(destino);
  }
</script>

<div
  class={['progreso', { tactil }]}
  bind:this={pista}
  role="slider"
  tabindex="0"
  aria-label="Posición"
  aria-valuemin={0}
  aria-valuemax={Math.round(duracion)}
  aria-valuenow={Math.round(mostrado)}
  aria-valuetext={formatearTiempo(mostrado)}
  onpointerdown={entrar}
  onpointermove={mover}
  onpointerup={soltar}
  onpointercancel={dejar}
  onpointerleave={() => (cursor = null)}
>
  <div class="pista"><div class="almacenado" style:width="{almacenado * 100}%"></div><div class="relleno" style:width="{fraccion * 100}%"></div></div>
  {#if tactil}<span class="tirador" style:left="{fraccion * 100}%"></span>{/if}
  {#if cursor && duracion > 0}
    <div class="burbuja" style:left="{cursor.x}px">{formatearTiempo(arrastre ?? cursor.t)}</div>
  {/if}
</div>

<style>
  /* Barra de progreso: alta de pulsar (20 px) con una pista fina dentro. */
  .progreso {
    position: relative;
    height: 20px;
    display: flex;
    align-items: center;
    cursor: pointer;
    touch-action: none;
  }
  .pista {
    position: relative;
    width: 100%;
    height: 4px;
    background: rgba(255, 255, 255, 0.3);
    border-radius: 2px;
    overflow: hidden;
  }
  .progreso:hover .pista,
  .progreso:focus-visible .pista {
    height: 8px;
  }
  /* Lo ya descargado, por detrás del avance. */
  .almacenado {
    position: absolute;
    inset: 0 auto 0 0;
    background: rgba(255, 255, 255, 0.35);
  }
  .relleno {
    position: relative;
    height: 100%;
    background: #e5484d;
  }
  .burbuja {
    position: absolute;
    bottom: 24px;
    transform: translateX(-50%);
    padding: 2px 8px;
    background: rgba(0, 0, 0, 0.9);
    border: 1px solid #666;
    border-radius: 4px;
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    pointer-events: none;
    white-space: nowrap;
  }
  .tactil {
    height: 48px;
  }
  .tactil .pista,
  .tactil:hover .pista {
    height: 5px;
  }
  .tactil .relleno {
    background: var(--acento);
  }
  .tirador {
    position: absolute;
    width: 18px;
    height: 18px;
    margin-left: -9px;
    border-radius: 50%;
    background: var(--acento);
    pointer-events: none;
  }
  .tactil .burbuja {
    bottom: 48px;
    padding: 4px 12px;
    font-size: 16px;
  }
</style>
