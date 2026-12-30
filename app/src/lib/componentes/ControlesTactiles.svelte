<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { Idioma } from '../../../../core/src/index.ts';
  import { alAtras } from '../atras.svelte.ts';
  import { crearToques, zonaDe } from '../toques.ts';
  import { formatearTiempo } from '../saltos.ts';
  import { servidoresElegibles } from '../servidores.ts';
  import { VELOCIDADES, etiquetaVelocidad } from '../velocidad.ts';
  import BarraProgreso from './BarraProgreso.svelte';
  import PanelEpisodios, { type DatosEpisodios } from './PanelEpisodios.svelte';

  /**
   * Los controles del Reproductor para el dedo. No guardan nada del vídeo: avisan al Reproductor de lo que se pide.
   * Un toque en la imagen los enseña u oculta; dos seguidos en un lado saltan.
   */
  let {
    aid,
    titulo,
    numeros,
    numero,
    siguiente,
    idioma,
    servidor,
    calidad,
    clave,
    pedirServidores,
    pedirEpisodios,
    difuminar,
    posicion,
    duracion,
    almacenado,
    pausa,
    velocidad,
    saltoCorto,
    saltoLargo,
    visibles,
    terminado,
    esperando,
    ocupado,
    panel = $bindable(null),
    arrastrando = $bindable(false),
    alAlternarControles,
    alUsar,
    alVolver,
    alPausar,
    alSaltar,
    alIrA,
    alCambiarEpisodio,
    alElegirVelocidad,
    alElegirServidor,
    alElegirIdioma,
  }: {
    aid: number;
    titulo: string;
    numeros: number[];
    numero: number;
    siguiente: number | undefined;
    idioma: Idioma;
    servidor: string | undefined;
    calidad: number | undefined;
    /** Identifica episodio e idioma: si cambia, se vuelve a pedir la lista de servidores. */
    clave: string;
    pedirServidores: () => Promise<string[]>;
    /** Lo visto y lo empezado de la serie, para el panel de episodios. */
    pedirEpisodios: () => Promise<DatosEpisodios>;
    difuminar: boolean;
    posicion: number;
    duracion: number;
    almacenado: number;
    pausa: boolean;
    velocidad: number;
    saltoCorto: number;
    saltoLargo: number;
    visibles: boolean;
    terminado: boolean;
    esperando: boolean;
    /** Cambiando de servidor o de idioma. */
    ocupado: boolean;
    panel?: 'velocidad' | 'episodios' | 'idioma' | null;
    arrastrando?: boolean;
    alAlternarControles: () => void;
    /** Se tocó un control: los controles siguen a la vista un rato más. */
    alUsar: () => void;
    alVolver: () => void;
    alPausar: () => void;
    alSaltar: (segundos: number) => void;
    alIrA: (segundos: number) => void;
    alCambiarEpisodio: (numero: number | undefined) => void;
    alElegirVelocidad: (v: number) => void;
    alElegirServidor: (nombre: string, delEpisodio: string[]) => void;
    alElegirIdioma: (i: Idioma) => void;
  } = $props();

  /** El destello de un salto con doble toque: cuánto se lleva saltado en ese lado. */
  let destello = $state<{ sentido: -1 | 1; segundos: number } | null>(null);
  let temporizador: ReturnType<typeof setTimeout> | undefined;

  const toques = crearToques({
    alternar: () => alAlternarControles(),
    saltar: (sentido, veces) => {
      alSaltar(sentido * saltoCorto);
      destello = { sentido, segundos: saltoCorto * veces };
      clearTimeout(temporizador);
      temporizador = setTimeout(() => (destello = null), 600);
    },
  });
  onDestroy(() => {
    toques.terminar();
    clearTimeout(temporizador);
  });

  function tocarImagen(e: MouseEvent) {
    if (panel) {
      panel = null;
      return;
    }
    toques.tocar(zonaDe(e.clientX, window.innerWidth));
  }

  $effect(() => {
    if (panel) return alAtras(() => (panel = null));
  });

  let servidores = $state<{ clave: string; lista: Promise<string[]> } | null>(null);
  function abrirIdioma() {
    // Con un episodio descargado no hay servidores que elegir.
    if (servidor && servidores?.clave !== clave) {
      const lista = pedirServidores().catch((e) => {
        console.error(e);
        return [];
      });
      servidores = { clave, lista };
    }
    panel = 'idioma';
  }

  let episodios = $state<DatosEpisodios | null>(null);
  function abrirEpisodios() {
    panel = 'episodios';
    // Cada vez que se abre: el actual pudo pasar a visto. Si falla, la lista sirve igual para cambiar de episodio.
    pedirEpisodios().then(
      (d) => (episodios = d),
      (e) => console.error('panel de episodios:', e),
    );
  }

  /** Elige y cierra el panel; lo que ya estaba elegido no se vuelve a pedir. */
  function elegir(cambia: boolean, accion: () => void) {
    panel = null;
    if (cambia) accion();
  }
</script>

{#snippet opcion(texto: string, elegida: boolean, accion: () => void, nota = '')}
  <button class="fila" role="menuitemradio" aria-checked={elegida} onclick={() => elegir(!elegida, accion)}>
    <span>{texto}{#if nota}<small>{nota}</small>{/if}</span>
    {#if elegida}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{/if}
  </button>
{/snippet}

{#snippet salto(sentido: -1 | 1)}
  <button class="salto" aria-label="{sentido < 0 ? 'Retroceder' : 'Avanzar'} {saltoCorto} segundos" onclick={() => alSaltar(sentido * saltoCorto)}>
    <svg viewBox="0 0 24 24" aria-hidden="true">
      {#if sentido < 0}<path d="M5 8a8.5 8.5 0 1 1-1.5 5M5 3v5h5" />{:else}<path d="M19 8a8.5 8.5 0 1 0 1.5 5M19 3v5h-5" />{/if}
    </svg>
    <span aria-hidden="true">{saltoCorto}</span>
  </button>
{/snippet}

<!-- Con el teclado o un lector, los controles se alcanzan por sus botones; la imagen es solo para el dedo. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="imagen" data-testid="imagen" onclick={tocarImagen}></div>

{#if destello}
  <div class={['destello', { derecha: destello.sentido > 0 }]} role="status">
    {destello.sentido > 0 ? '+' : '−'}{destello.segundos} s
  </div>
{/if}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class={['controles', { ocultos: !visibles }]} inert={!visibles} onclickcapture={alUsar}>
  <header>
    <button class="redondo" aria-label="Volver" onclick={alVolver}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 12H5M11 6l-6 6 6 6" /></svg>
    </button>
    <p class="titulo"><strong>{titulo}</strong><span>&nbsp;· Episodio {numero}</span></p>
  </header>

  {#if !terminado}
    <div class="centro">
      {@render salto(-1)}
      <!-- Mientras carga, la rueda de espera ocupa este sitio. -->
      <button class={['pausa', { hueco: esperando }]} aria-label={pausa ? 'Reanudar' : 'Pausar'} onclick={alPausar}>
        <svg viewBox="0 0 24 24" aria-hidden="true">
          {#if pausa}<path d="M7 4.5v15l13-7.5z" />{:else}<path d="M6 4h4v16H6zM14 4h4v16h-4z" />{/if}
        </svg>
      </button>
      {@render salto(1)}
    </div>
  {/if}

  <footer>
    <div class="linea">
      <div class="barra"><BarraProgreso {posicion} {duracion} {almacenado} alSaltar={alIrA} bind:arrastrando tactil /></div>
      <span class="tiempo" role="img" aria-label="Quedan {formatearTiempo(Math.max(0, duracion - posicion))}">{formatearTiempo(Math.max(0, duracion - posicion))}</span>
    </div>
    <div class="botones">
      <button aria-haspopup="menu" onclick={() => (panel = 'velocidad')}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 16a8 8 0 1 1 16 0M12 16l4-5" /></svg>
        Velocidad ({etiquetaVelocidad(velocidad)})
      </button>
      <button aria-haspopup="menu" onclick={abrirEpisodios}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h11M4 12h11M4 18h7M18 11v7l4-3.5z" /></svg>
        Episodios
      </button>
      <button aria-haspopup="menu" disabled={ocupado} onclick={abrirIdioma}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5h16v12H9l-5 4zM8 11h8" /></svg>
        {servidor ? 'Idioma y servidor' : 'Idioma'}
      </button>
      <button onclick={() => alSaltar(saltoLargo)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6l7 6-7 6zM13 6l7 6-7 6z" /></svg>
        Saltar {saltoLargo} s
      </button>
      <button disabled={siguiente === undefined} onclick={() => alCambiarEpisodio(siguiente)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5v14l11-7zM19 5v14" /></svg>
        Siguiente
      </button>
    </div>
  </footer>
</div>

{#if panel}
  <div class="panel" role="menu" aria-label={panel === 'velocidad' ? 'Velocidad' : panel === 'episodios' ? 'Episodios' : servidor ? 'Idioma y servidor' : 'Idioma'}>
    {#if panel === 'velocidad'}
      <p>Velocidad</p>
      {#each VELOCIDADES as v (v)}{@render opcion(etiquetaVelocidad(v), v === velocidad, () => alElegirVelocidad(v))}{/each}
    {:else if panel === 'episodios'}
      <p>Episodios</p>
      <PanelEpisodios {aid} {titulo} {numeros} {numero} {difuminar} datos={episodios} alElegir={(n) => elegir(n !== numero, () => alCambiarEpisodio(n))} />
    {:else}
      <p>Idioma</p>
      {#each [['SUB', 'Subtitulado'], ['DUB', 'Doblado']] as const as [i, nombre] (i)}
        {@render opcion(nombre, i === idioma, () => alElegirIdioma(i))}
      {/each}
      {#if servidor}
        <p class="otro">Servidor</p>
        {#await servidores?.lista}
          <span class="nota">Buscando servidores…</span>
        {:then lista}
          {#each servidoresElegibles([servidor, ...(lista ?? [])]) as s (s)}
            {@render opcion(s, s === servidor, () => alElegirServidor(s, lista?.length ? lista : [s]), s === servidor && calidad ? `${calidad}p` : '')}
          {/each}
        {/await}
      {/if}
    {/if}
  </div>
{/if}

<style>
  .imagen {
    position: absolute;
    inset: 0;
    touch-action: manipulation;
  }
  .controles {
    position: absolute;
    inset: 0;
    background: linear-gradient(rgb(0 0 0 / 0.7), rgb(0 0 0 / 0.25) 30%, rgb(0 0 0 / 0.25) 62%, rgb(0 0 0 / 0.8));
    /* El hueco entre botones es de la imagen: ahí van los toques. */
    pointer-events: none;
    user-select: none;
    transition: opacity 0.2s;
  }
  .controles.ocultos {
    opacity: 0;
  }
  .controles:not(.ocultos) :is(button, .barra) {
    pointer-events: auto;
  }
  header,
  footer {
    position: absolute;
    right: 24px;
    left: 24px;
  }
  /* La columna de la derecha, vacía, deja el título en el centro de la pantalla. */
  header {
    top: calc(var(--borde-arriba) + 6px);
    display: grid;
    grid-template-columns: 48px minmax(0, 1fr) 48px;
    align-items: center;
  }
  footer {
    bottom: calc(var(--borde-abajo) + 6px);
  }
  .titulo {
    display: flex;
    justify-content: center;
    margin: 0;
    white-space: nowrap;
  }
  .titulo strong {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .controles button {
    display: grid;
    place-items: center;
    min-width: 48px;
    min-height: 48px;
    padding: 0;
    border: 0;
    background: none;
  }
  .centro {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: clamp(24px, 11vw, 110px);
  }
  .controles button.salto {
    position: relative;
    width: 64px;
    height: 64px;
  }
  .salto svg {
    width: 50px;
    height: 50px;
    stroke-width: 1.5;
  }
  .salto span {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    padding-top: 5px;
    font-size: 0.9375rem;
    font-weight: 700;
  }
  .controles button.pausa {
    width: 76px;
    height: 76px;
  }
  .controles button.hueco {
    visibility: hidden;
  }
  svg {
    width: 26px;
    height: 26px;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .pausa svg {
    width: 58px;
    height: 58px;
    fill: currentColor;
    stroke: none;
  }
  .linea {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .barra {
    flex: 1;
    /* El tirador sobresale por la izquierda al empezar. */
    margin-left: 9px;
  }
  .tiempo {
    font-size: 0.9375rem;
    font-variant-numeric: tabular-nums;
  }
  /* En una pantalla estrecha o con la letra grande la fila se desliza, en vez de cortar los textos. */
  .botones {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .controles:not(.ocultos) .botones {
    pointer-events: auto;
  }
  .controles .botones button {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    font-size: 0.875rem;
    font-weight: 600;
    white-space: nowrap;
  }
  .destello {
    position: absolute;
    inset: 0 auto 0 0;
    width: 36%;
    display: grid;
    place-items: center;
    border-radius: 0 50% 50% 0;
    background: rgb(255 255 255 / 0.14);
    font-size: 1.5rem;
    font-weight: 700;
    text-shadow: 0 1px 4px rgb(0 0 0 / 0.8);
    pointer-events: none;
  }
  .destello.derecha {
    inset: 0 0 0 auto;
    border-radius: 50% 0 0 50%;
  }
  .panel {
    position: absolute;
    inset: 0 0 0 auto;
    width: min(360px, 80vw);
    box-sizing: border-box;
    padding: calc(var(--borde-arriba) + 14px) 20px calc(var(--borde-abajo) + 14px) 14px;
    overflow-y: auto;
    background: rgb(18 18 18 / 0.97);
    animation: entrar 0.2s ease-out;
  }
  .panel p {
    margin: 0;
    padding: 6px 14px 12px;
    font-weight: 700;
  }
  .panel p.otro {
    padding-top: 18px;
  }
  .fila {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    min-height: 48px;
    padding: 0 14px;
    border: 0;
    border-radius: 10px;
    background: none;
    text-align: left;
  }
  .fila[aria-checked='true'] {
    background: rgb(255 255 255 / 0.12);
    font-weight: 700;
  }
  .fila small {
    margin-left: 10px;
    color: #c4c4c4;
    font-size: 0.875rem;
    font-weight: 400;
  }
  .panel svg {
    width: 20px;
    height: 20px;
  }
  .nota {
    padding: 0 14px;
    color: #c4c4c4;
  }
  @keyframes entrar {
    from {
      transform: translateX(100%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .controles {
      transition: none;
    }
    .panel {
      animation: none;
    }
  }
</style>
