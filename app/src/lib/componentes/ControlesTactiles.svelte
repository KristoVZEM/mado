<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { Idioma } from '../../../../core/src/index.ts';
  import { alAtras } from '../atras.svelte.ts';
  import { crearToques, zonaDe } from '../toques.ts';
  import { formatearTiempo } from '../saltos.ts';
  import { servidoresElegibles } from '../servidores.ts';
  import { VELOCIDADES, etiquetaVelocidad } from '../velocidad.ts';
  import BarraProgreso from './BarraProgreso.svelte';

  /**
   * Los controles del Reproductor para el dedo. No guardan nada del vídeo: avisan al Reproductor de lo que se pide.
   * Un toque en la imagen los enseña u oculta; dos seguidos en un lado saltan.
   */
  let {
    titulo,
    numero,
    anterior,
    siguiente,
    idioma,
    servidor,
    calidad,
    clave,
    pedirServidores,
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
    titulo: string;
    numero: number;
    anterior: number | undefined;
    siguiente: number | undefined;
    idioma: Idioma;
    servidor: string | undefined;
    calidad: number | undefined;
    /** Identifica episodio e idioma: si cambia, se vuelve a pedir la lista de servidores. */
    clave: string;
    pedirServidores: () => Promise<string[]>;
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
    panel?: 'velocidad' | 'servidor' | 'idioma' | null;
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
  function abrirServidores() {
    if (servidores?.clave !== clave) {
      const lista = pedirServidores().catch((e) => {
        console.error(e);
        return [];
      });
      servidores = { clave, lista };
    }
    panel = 'servidor';
  }

  /** Elige y cierra el panel; lo que ya estaba elegido no se vuelve a pedir. */
  function elegir(cambia: boolean, accion: () => void) {
    panel = null;
    if (cambia) accion();
  }
</script>

{#snippet opcion(texto: string, elegida: boolean, accion: () => void)}
  <button role="menuitemradio" aria-checked={elegida} onclick={() => elegir(!elegida, accion)}>
    {texto}
    {#if elegida}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg>{/if}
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
    <p class="titulo"><strong>{titulo}</strong><span>Episodio {numero}</span></p>
    <button class="opcion" aria-haspopup="menu" aria-label="Velocidad de reproducción" onclick={() => (panel = 'velocidad')}>
      {etiquetaVelocidad(velocidad)}
    </button>
    {#if servidor}
      <button class="opcion" aria-haspopup="menu" aria-label="Servidor {servidor}. Elegir servidor" disabled={ocupado} onclick={abrirServidores}>
        {calidad ? `${calidad}p · ` : ''}{servidor}
      </button>
    {/if}
    <button class="opcion" aria-haspopup="menu" aria-label="Idioma {idioma}. Elegir idioma" disabled={ocupado} onclick={() => (panel = 'idioma')}>
      {idioma}
    </button>
  </header>

  {#if !terminado}
    <div class="centro">
      <button class="redondo" aria-label="Episodio anterior" disabled={anterior === undefined} onclick={() => alCambiarEpisodio(anterior)}>
        <svg class="relleno" viewBox="0 0 24 24" aria-hidden="true"><path d="M19 5v14L8 12zM5 5v14" /></svg>
      </button>
      <button class="salto" aria-label="Retroceder {saltoCorto} segundos" onclick={() => alSaltar(-saltoCorto)}>−{saltoCorto}</button>
      <!-- Mientras carga, la rueda de espera ocupa este sitio. -->
      <button class={['pausa', { hueco: esperando }]} aria-label={pausa ? 'Reanudar' : 'Pausar'} onclick={alPausar}>
        <svg class="relleno" viewBox="0 0 24 24" aria-hidden="true">
          {#if pausa}<path d="M8 5v14l11-7z" />{:else}<path class="barras" d="M8 6v12M16 6v12" />{/if}
        </svg>
      </button>
      <button class="salto" aria-label="Avanzar {saltoCorto} segundos" onclick={() => alSaltar(saltoCorto)}>+{saltoCorto}</button>
      <button class="redondo" aria-label="Episodio siguiente" disabled={siguiente === undefined} onclick={() => alCambiarEpisodio(siguiente)}>
        <svg class="relleno" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 5v14l11-7zM19 5v14" /></svg>
      </button>
    </div>
  {/if}

  <footer>
    <span class="tiempo">{formatearTiempo(posicion)}</span>
    <div class="barra"><BarraProgreso {posicion} {duracion} {almacenado} alSaltar={alIrA} bind:arrastrando tactil /></div>
    <span class="tiempo">{formatearTiempo(duracion)}</span>
    <button class="opcion" aria-label="Avanzar {saltoLargo} segundos" onclick={() => alSaltar(saltoLargo)}>+{saltoLargo} s</button>
  </footer>
</div>

{#if panel}
  <div class="panel" role="menu" aria-label={panel === 'velocidad' ? 'Velocidad' : panel === 'servidor' ? 'Servidor' : 'Idioma'}>
    {#if panel === 'velocidad'}
      <p>Velocidad</p>
      {#each VELOCIDADES as v (v)}{@render opcion(etiquetaVelocidad(v), v === velocidad, () => alElegirVelocidad(v))}{/each}
    {:else if panel === 'servidor'}
      <p>Servidor</p>
      {#await servidores?.lista}
        <span class="nota">Buscando servidores…</span>
      {:then lista}
        {#each servidoresElegibles([servidor ?? '', ...(lista ?? [])].filter(Boolean)) as s (s)}
          {@render opcion(s, s === servidor, () => alElegirServidor(s, lista?.length ? lista : [s]))}
        {/each}
      {/await}
    {:else}
      <p>Idioma</p>
      {#each [['SUB', 'Subtitulado'], ['DUB', 'Doblado']] as const as [i, nombre] (i)}
        {@render opcion(nombre, i === idioma, () => alElegirIdioma(i))}
      {/each}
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
    display: flex;
    align-items: center;
  }
  header {
    top: calc(var(--borde-arriba) + 10px);
    gap: 8px;
  }
  footer {
    bottom: calc(var(--borde-abajo) + 12px);
    gap: 14px;
    padding-left: 12px;
  }
  .titulo {
    display: grid;
    flex: 1;
    min-width: 0;
    margin: 0;
    line-height: 1.35;
  }
  .titulo strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .titulo span {
    color: #d6d6d6;
    font-size: 0.875rem;
  }
  .controles button {
    display: grid;
    place-items: center;
    min-width: 48px;
    min-height: 48px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: none;
    font-weight: 700;
  }
  .controles button.opcion {
    padding: 0 16px;
    border: 1px solid rgb(255 255 255 / 0.3);
    background: rgb(0 0 0 / 0.35);
    font-size: 0.9375rem;
    white-space: nowrap;
  }
  .centro {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: clamp(12px, 3.5vw, 36px);
  }
  .controles button.salto {
    width: 56px;
    height: 56px;
    border: 2px solid rgb(255 255 255 / 0.75);
    font-size: 1.125rem;
  }
  .controles button.pausa {
    width: 76px;
    height: 76px;
    background: rgb(0 0 0 / 0.5);
  }
  .controles button.hueco {
    visibility: hidden;
  }
  svg {
    width: 26px;
    height: 26px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .relleno {
    fill: currentColor;
  }
  .pausa svg {
    width: 36px;
    height: 36px;
  }
  .barras {
    stroke-width: 4;
  }
  .barra {
    flex: 1;
  }
  .tiempo {
    font-size: 0.9375rem;
    font-variant-numeric: tabular-nums;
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
    width: min(320px, 80vw);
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
  .panel button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    min-height: 48px;
    padding: 0 14px;
    border: 0;
    background: none;
    text-align: left;
  }
  .panel button[aria-checked='true'] {
    background: rgb(255 255 255 / 0.12);
    font-weight: 700;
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
