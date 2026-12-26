<script lang="ts">
  import type { Snippet } from 'svelte';
  import { CARRIL, ICONOS_SECCION } from './lib/carril.ts';
  import AvisoActualizacion from './lib/componentes/AvisoActualizacion.svelte';
  import AvisoFuente from './lib/componentes/AvisoFuente.svelte';
  import AvisoDescargas from './lib/componentes/AvisoDescargas.svelte';
  import { irASeccion, nav } from './lib/navegacion.svelte.ts';
  import { colaDescargas } from './lib/descargas.svelte.ts';
  import { pantalla, sobreImagen } from './lib/pantalla.svelte.ts';
  import { funciones } from './lib/sistema.ts';

  let { children }: { children: Snippet } = $props();

  /** Mientras baja un episodio, un anillo alrededor del icono de Descargas (vacío si aún no se sabe el total). */
  const activa = $derived(colaDescargas.estado.activa);
  const fraccion = $derived(activa?.total ? Math.min(1, activa.hechos / activa.total) : 0);
  /** Perímetro de un círculo de radio 10,5. */
  const PERIMETRO = 2 * Math.PI * 10.5;

  /** Pasados 20 px de desplazamiento, la píldora gana fondo y pierde el degradado de detrás. */
  let desplazado = $state(false);

  /** En el móvil, Ajustes sale de la píldora: se abre desde Inicio. */
  const secciones = $derived(pantalla.movil ? CARRIL.filter((e) => e.id !== 'ajustes') : CARRIL);
  /** La Ficha es oscura también en el tema claro. */
  const oscura = $derived(nav.superior !== null);
</script>

<svelte:window onscroll={() => (desplazado = window.scrollY > 20)} />

<div class="armazon">
  <div class="velo" class:oculto={desplazado} aria-hidden="true"></div>
  {#if funciones.tactil}
    <!-- Tras la hora y la batería: al bajar, el contenido no se mezcla con ellas. -->
    <div class="franja" class:oscura class:sobre-imagen={sobreImagen()} class:visible={pantalla.bajado > 4} aria-hidden="true"></div>
    <div class="sombra" class:oscura aria-hidden="true"></div>
  {/if}
  <nav class="cabecera" class:desplazado class:zona-oscura={pantalla.movil && oscura} class:oscura aria-label="Secciones">
    {#each secciones as e (e.id)}
      <button
        class="elemento"
        class:aparte={e.id === 'ajustes'}
        title={e.nombre}
        aria-label={e.nombre}
        aria-current={nav.seccion === e.id && !nav.superior ? 'page' : undefined}
        onclick={() => irASeccion(e.id)}
      >
        <span class="icono">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONOS_SECCION[e.id]} /></svg>
          {#if e.id === 'descargas' && activa}
            <svg class="anillo" viewBox="0 0 24 24" aria-hidden="true">
              <circle class="fondo-anillo" cx="12" cy="12" r="10.5" />
              <circle class="avance" cx="12" cy="12" r="10.5" stroke-dasharray="{fraccion * PERIMETRO} {PERIMETRO}" />
            </svg>
          {/if}
        </span>
        <span class="nombre">{e.nombre}</span>
      </button>
    {/each}
  </nav>
  <div class="contenido">
    {@render children()}
  </div>
  <!-- Pila de avisos globales: tarjetas flotantes en la esquina, una encima de otra si coinciden. -->
  <div class="pila-avisos">
    <AvisoActualizacion />
    <AvisoFuente />
    <AvisoDescargas />
  </div>
</div>

<style>
  /* Fija abajo a la derecha. Por encima del contenido y de la cabecera; por debajo de los menús desplegables (30). El hueco
     entre tarjetas no recoge clics: solo las tarjetas (`pointer-events: auto` en app.css). */
  .pila-avisos {
    position: fixed;
    right: 24px;
    bottom: 24px;
    z-index: 25;
    width: min(360px, calc(100vw - 32px));
    display: flex;
    flex-direction: column;
    gap: 12px;
    pointer-events: none;
  }
  .armazon {
    min-height: 100vh;
    background: var(--fondo);
  }
  /* Degradado tras la píldora: deja leer la cabecera sobre un banner claro. */
  .velo {
    position: fixed;
    inset: 0 0 auto 0;
    height: 88px;
    z-index: 19;
    background: var(--velo-cabecera);
    pointer-events: none;
    transition: opacity 300ms;
  }
  .velo.oculto {
    opacity: 0;
  }
  /* Píldora flotante centrada: se queda fija sobre el contenido y sobre los banners. */
  .cabecera {
    position: fixed;
    top: 12px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px;
    background: var(--cabecera-fondo);
    backdrop-filter: blur(12px);
    border: 1px solid var(--borde);
    border-radius: 999px;
    transition: all 300ms;
  }
  .cabecera.desplazado {
    background: var(--cabecera-fondo-desplazada);
    backdrop-filter: blur(5px);
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
  }
  .elemento {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 34px;
    padding: 0 12px;
    border: 0;
    border-radius: 999px;
    background: none;
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  .elemento.aparte {
    margin-left: 6px;
  }
  .elemento:hover:not(:disabled) {
    background: var(--hover-cabecera);
    color: var(--texto);
  }
  .elemento[aria-current='page'] {
    color: var(--texto);
    background: var(--superficie-2);
  }
  .elemento:focus-visible {
    outline: 2px solid var(--anillo);
  }
  /* Con la ventana estrecha solo quedan los iconos. */
  @media (max-width: 820px) {
    .nombre {
      display: none;
    }
    .elemento {
      padding: 0 12px;
    }
  }
  /* Android: franja tras la hora. Sobre una imagen, un degradado; en el resto, el fondo de la página. */
  .franja {
    position: fixed;
    inset: 0 0 auto 0;
    height: var(--borde-arriba);
    z-index: 21;
    background: var(--fondo);
    opacity: 0;
    pointer-events: none;
    transition: opacity 200ms;
  }
  .franja.visible {
    opacity: 1;
  }
  .franja.oscura {
    background: #0a0a0a;
  }
  .franja.sobre-imagen {
    background: linear-gradient(rgb(10 10 10 / 0.85), transparent);
  }
  .sombra {
    display: none;
  }
  :global([data-tactil]) .cabecera {
    top: calc(12px + var(--borde-arriba));
  }
  :global([data-tactil]) .elemento {
    min-height: 48px;
    padding: 0 16px;
  }
  :global([data-tactil]) .velo {
    height: calc(88px + var(--borde-arriba));
  }
  :global([data-tactil]) .pila-avisos {
    bottom: calc(24px + var(--borde-abajo));
  }
  /* Móvil: la píldora va abajo, al alcance del pulgar, con el nombre bajo cada icono. */
  :global([data-movil]) .velo {
    display: none;
  }
  :global([data-movil]) .sombra {
    --f: var(--fondo-rgb);
    display: block;
    position: fixed;
    inset: auto 0 0 0;
    height: calc(120px + var(--borde-abajo));
    z-index: 19;
    background: linear-gradient(to top, rgb(var(--f)) 25%, transparent);
    pointer-events: none;
  }
  :global([data-movil]) .sombra.oscura {
    --f: 10 10 10;
  }
  :global([data-movil]) .cabecera {
    top: auto;
    bottom: max(12px, calc(6px + var(--borde-abajo)));
    display: grid;
    grid-auto-columns: minmax(0, 1fr);
    grid-auto-flow: column;
    gap: 0;
    box-sizing: border-box;
    width: min(400px, calc(100% - 24px));
    height: 66px;
    background: var(--pildora);
    backdrop-filter: none;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.35);
    transition: none;
  }
  :global([data-movil]) .cabecera.oscura {
    background: rgb(34 34 34 / 0.94);
  }
  :global([data-movil]) .elemento {
    flex-direction: column;
    justify-content: center;
    gap: 3px;
    padding: 0;
    font-size: clamp(0.6875rem, 2.7vw, 0.75rem);
    line-height: 1.2;
  }
  :global([data-movil]) .elemento[aria-current='page'] {
    background: var(--relleno-activo);
    font-weight: 700;
  }
  :global([data-movil]) .nombre {
    display: block;
  }
  :global([data-movil]) .elemento svg:not(.anillo) {
    width: 22px;
    height: 22px;
  }
  :global([data-movil]) .pila-avisos {
    right: var(--margen);
    bottom: calc(92px + var(--borde-abajo));
    width: calc(100vw - 2 * var(--margen));
  }
  /* Escribiendo, la píldora quedaría sobre el teclado. */
  :global([data-teclado]) .cabecera,
  :global([data-teclado]) .sombra {
    display: none;
  }
  svg {
    width: 16px;
    height: 16px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .icono {
    position: relative;
    display: inline-grid;
    place-items: center;
  }
  /* El anillo rodea el icono por fuera; empieza arriba y avanza en el sentido de las agujas del reloj. */
  .anillo {
    position: absolute;
    width: 26px;
    height: 26px;
    transform: rotate(-90deg);
    stroke-width: 2;
  }
  .fondo-anillo {
    stroke: var(--borde);
  }
  .avance {
    stroke: var(--acento);
    transition: stroke-dasharray 400ms;
  }
  /* `flow-root`: el margen superior de los avisos no se escapa del armazón. Si se escapaba, bajaba su fondo opaco y,
     como la ventana es transparente (por el vídeo de mpv), por arriba se veía lo que hubiera detrás. */
  .contenido {
    min-width: 0;
    display: flow-root;
  }
  @media (prefers-reduced-motion: reduce) {
    .cabecera,
    .franja,
    .velo {
      transition: none;
    }
  }
</style>
