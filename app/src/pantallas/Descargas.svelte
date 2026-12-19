<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import Portada from '../lib/componentes/Portada.svelte';
  import Vacio from '../lib/componentes/Vacio.svelte';
  import { crearConfirmacion } from '../lib/confirmar.ts';
  import { episodiosVistos } from '../lib/datos.ts';
  import {
    abrirCarpetaDescargas,
    borrarDescargas,
    cancelarDescarga,
    carpetaDescargas,
    pausarDescarga,
    pausarTodo,
    reanudarDescarga,
    type FilaDescarga,
  } from '../lib/descargas.ts';
  import { colaDescargas, recargarDescargas } from '../lib/descargas.svelte.ts';
  import { agrupar, porcentaje, textoMotivo, textoTamano, textoVelocidad, type GrupoSerie } from '../lib/descargasVista.ts';
  import { textoDeError } from '../lib/errores.ts';
  import { abrir, irASeccion } from '../lib/navegacion.svelte.ts';

  let libre = $state<number | null>(null);
  let error = $state('');
  let verCola = $state(false);
  let abiertos = $state<number[]>([]);
  /** Episodios vistos de cada serie desplegada (para el punto verde). */
  let vistos = $state<Record<number, number[]>>({});
  /** Lo que espera la segunda pulsación de «Borrar»: `aid` (toda la serie) o `aid:numero`. */
  let pidiendoBorrar = $state<string | null>(null);
  const confirmarBorrar = crearConfirmacion<string>((p) => (pidiendoBorrar = p));
  onDestroy(() => confirmarBorrar.cancelar());

  const vista = $derived(agrupar(colaDescargas.filas));
  const estado = $derived(colaDescargas.estado);
  const total = $derived(vista.descargadas.reduce((s, g) => s + g.bytes, 0));
  /** La del evento de progreso si es la misma fila (la tabla solo se relee al cambiar de estado). */
  const activaEnVivo = $derived(
    vista.activa && estado.activa?.aid === vista.activa.aid && estado.activa.numero === vista.activa.numero ? estado.activa : null,
  );
  const hayAlgo = $derived(colaDescargas.filas.length > 0);
  const enCurso = $derived(vista.activa !== null || vista.problemas.length > 0 || vista.enCola.length > 0);
  const avisoCola = $derived.by(() => {
    if (estado.motivoCola) return textoMotivo(estado.motivoCola);
    if (estado.pausada) return { corto: 'En pausa', detalle: 'Pulsa reanudar para seguir.' };
    if (estado.streaming && enCurso) return { corto: 'En pausa', detalle: 'Sigue sola al dejar de ver el episodio.' };
    return null;
  });

  onMount(async () => {
    await recargarDescargas();
    try {
      libre = (await carpetaDescargas()).libre;
    } catch (e) {
      console.error(e);
    }
  });

  /** Ejecuta una acción de la cola; si falla, se dice arriba y se relee la tabla. */
  async function hacer(accion: () => Promise<unknown>) {
    error = '';
    try {
      await accion();
    } catch (e) {
      console.error(e);
      error = textoDeError(e);
    }
    await recargarDescargas();
  }

  const nombreEp = (f: Pick<FilaDescarga, 'titulo' | 'numero'>) => `${f.titulo} · Ep ${f.numero}`;

  function abrirFicha(g: Pick<FilaDescarga, 'aid' | 'slug' | 'titulo'>) {
    abrir({ tipo: 'ficha', anime: { aid: g.aid, slug: g.slug, title: g.titulo } });
  }

  function reproducir(g: GrupoSerie, f: FilaDescarga) {
    abrir({
      tipo: 'reproducir',
      anime: { aid: g.aid, slug: g.slug, title: g.titulo },
      // El siguiente episodio es el siguiente descargado: se sigue viendo sin red.
      numeros: g.episodios.map((e) => e.numero),
      numero: f.numero,
      idioma: f.idioma,
      origen: 'local',
    });
  }

  async function alternarGrupo(aid: number) {
    if (abiertos.includes(aid)) {
      abiertos = abiertos.filter((a) => a !== aid);
      return;
    }
    abiertos = [...abiertos, aid];
    if (!(aid in vistos)) vistos[aid] = await episodiosVistos(aid).catch(() => []);
  }

  function borrar(aid: number, numero: number | null) {
    const clave = numero === null ? `${aid}` : `${aid}:${numero}`;
    if (confirmarBorrar.pedir(clave)) void hacer(() => borrarDescargas(aid, numero === null ? null : [numero]));
  }
</script>

<main class="pantalla">
  <header class="cabecera">
    <h1>Descargas</h1>
    {#if hayAlgo || libre !== null}
      <span class="resumen">
        {textoTamano(total)}{#if libre !== null}&nbsp;· {textoTamano(libre)} libres{/if}
      </span>
    {/if}
    {#if enCurso}
      <button
        class="icono"
        title={estado.pausada ? 'Reanudar todo' : 'Pausar todo'}
        aria-label={estado.pausada ? 'Reanudar todo' : 'Pausar todo'}
        onclick={() => hacer(() => pausarTodo(!estado.pausada))}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          {#if estado.pausada}<path d="M8 5v14l11-7z" />{:else}<path d="M8 5v14M16 5v14" />{/if}
        </svg>
      </button>
    {/if}
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if avisoCola}<p class="aviso-cola" title={avisoCola.detalle}>{avisoCola.corto} · {avisoCola.detalle}</p>{/if}

  {#if enCurso}
    <section aria-labelledby="titulo-en-curso">
      <h2 id="titulo-en-curso">En curso</h2>
      {#if vista.activa}
        {@const f = vista.activa}
        {@const pct = activaEnVivo ? porcentaje(activaEnVivo) : null}
        <div class="activa">
          <button class="portada" onclick={() => abrirFicha(f)} aria-label={`Abrir ${f.titulo}`}>
            <Portada aid={f.aid} titulo={f.titulo} />
          </button>
          <div class="cuerpo">
            <strong>{nombreEp(f)}</strong>
            <span class="detalle">
              {pct === null ? 'Empezando…' : `${pct} %`}{#if activaEnVivo && activaEnVivo.velocidad > 0}&nbsp;· {textoVelocidad(activaEnVivo.velocidad)}{/if}
            </span>
            <progress max="100" value={pct ?? undefined} aria-label="Progreso"></progress>
          </div>
          <div class="acciones">
            <button onclick={() => hacer(() => pausarDescarga(f.aid, f.numero))}>Pausar</button>
            <button onclick={() => hacer(() => cancelarDescarga(f.aid, f.numero))}>Cancelar</button>
          </div>
        </div>
      {/if}

      {#if vista.problemas.length > 0}
        <ul class="lista">
          {#each vista.problemas as f (`${f.aid}-${f.numero}`)}
            {@const m = f.motivo ? textoMotivo(f.motivo) : { corto: 'Error', detalle: 'No se pudo descargar.' }}
            <li class="fila">
              <span class="nombre">{nombreEp(f)}</span>
              <span class="motivo" title={m.detalle}>{m.corto}</span>
              <button onclick={() => hacer(() => reanudarDescarga(f.aid, f.numero))}>Reintentar</button>
              <button aria-label={`Quitar ${nombreEp(f)}`} title="Quitar" onclick={() => hacer(() => cancelarDescarga(f.aid, f.numero))}>✕</button>
            </li>
          {/each}
        </ul>
      {/if}

      {#if vista.enCola.length > 0}
        <p class="en-cola">
          {vista.enCola.length} en cola
          <button class="enlace" aria-expanded={verCola} onclick={() => (verCola = !verCola)}>{verCola ? 'Ocultar' : 'Ver cola'}</button>
        </p>
        {#if verCola}
          <ul class="lista">
            {#each vista.enCola as f (`${f.aid}-${f.numero}`)}
              <li class="fila">
                <span class="nombre">{nombreEp(f)}{#if f.idioma === 'DUB'}&nbsp;<span class="etiqueta">DUB</span>{/if}</span>
                {#if f.estado === 'pausada'}
                  <span class="motivo suave">En pausa</span>
                  <button onclick={() => hacer(() => reanudarDescarga(f.aid, f.numero))}>Reanudar</button>
                {/if}
                <button aria-label={`Quitar ${nombreEp(f)}`} title="Quitar" onclick={() => hacer(() => cancelarDescarga(f.aid, f.numero))}>✕</button>
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </section>
  {/if}

  {#if vista.descargadas.length > 0}
    <section aria-labelledby="titulo-descargadas">
      <h2 id="titulo-descargadas">Descargadas</h2>
      <ul class="grupos">
        {#each vista.descargadas as g (g.aid)}
          {@const abierto = abiertos.includes(g.aid)}
          <li class="grupo" data-aid={g.aid}>
            <div class="cabeza">
              <button class="portada" onclick={() => abrirFicha(g)} aria-label={`Abrir ${g.titulo}`}>
                <Portada aid={g.aid} titulo={g.titulo} />
              </button>
              <button class="desplegar" aria-expanded={abierto} onclick={() => alternarGrupo(g.aid)}>
                <strong>{g.titulo}</strong>
                <span class="detalle">
                  {g.episodios.length} ep · {textoTamano(g.bytes)}{#if g.faltan > 0}&nbsp;· <span class="error">{g.faltan} {g.faltan === 1 ? 'falta' : 'faltan'}</span>{/if}
                </span>
                {#if g.raizInaccesible}<span class="detalle error">No se encuentra la carpeta</span>{/if}
              </button>
              <button class="icono" title="Abrir carpeta" aria-label={`Abrir la carpeta de ${g.titulo}`} onclick={() => hacer(() => abrirCarpetaDescargas(g.aid))}>
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6a1 1 0 0 1 1-1h5l2 2h9a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1z" /></svg>
              </button>
              <button
                class="icono"
                class:confirmando={pidiendoBorrar === `${g.aid}`}
                title={pidiendoBorrar === `${g.aid}` ? 'Pulsa otra vez para borrar' : 'Borrar la serie'}
                aria-label={pidiendoBorrar === `${g.aid}` ? `Pulsa otra vez para borrar ${g.titulo}` : `Borrar las descargas de ${g.titulo}`}
                onclick={() => borrar(g.aid, null)}
              >
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" /></svg>
              </button>
            </div>
            {#if abierto}
              <ul class="episodios">
                {#each g.episodios as f (f.numero)}
                  <li class="fila">
                    <button class="icono" aria-label={`Reproducir el episodio ${f.numero}`} title="Reproducir" disabled={f.falta === true} onclick={() => reproducir(g, f)}>
                      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 5v14l11-7z" /></svg>
                    </button>
                    <span class="nombre">
                      Ep {f.numero}
                      {#if vistos[g.aid]?.includes(f.numero)}<span class="visto" title="Visto" aria-label="Visto"></span>{/if}
                      {#if f.idioma === 'DUB'}<span class="etiqueta">DUB</span>{/if}
                      {#if f.falta === true}<span class="error">Falta el archivo</span>{/if}
                    </span>
                    <span class="detalle">{textoTamano(f.bytes)}</span>
                    <button
                      class="icono"
                      class:confirmando={pidiendoBorrar === `${g.aid}:${f.numero}`}
                      title={pidiendoBorrar === `${g.aid}:${f.numero}` ? 'Pulsa otra vez para borrar' : 'Borrar'}
                      aria-label={pidiendoBorrar === `${g.aid}:${f.numero}` ? `Pulsa otra vez para borrar el episodio ${f.numero}` : `Borrar el episodio ${f.numero}`}
                      onclick={() => borrar(g.aid, f.numero)}
                    >
                      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3" /></svg>
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  {#if colaDescargas.cargada && !hayAlgo}
    <Vacio titulo="No hay descargas" texto="Descarga episodios desde la ficha de una serie para verlos sin conexión.">
      <button class="principal" onclick={() => irASeccion('biblioteca')}>Ir a la Biblioteca</button>
    </Vacio>
  {/if}
</main>

<style>
  .cabecera {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-bottom: 20px;
  }
  .cabecera h1 {
    margin: 0;
  }
  .resumen {
    color: var(--texto-suave);
    font-variant-numeric: tabular-nums;
  }
  .cabecera .icono {
    margin-left: auto;
  }
  .icono {
    display: inline-grid;
    place-items: center;
    width: 36px;
    padding: 0;
  }
  .icono svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .icono.confirmando {
    border-color: var(--error);
    color: var(--error);
  }
  .aviso-cola {
    margin: 0 0 16px;
    padding: 10px 14px;
    border: 1px solid var(--borde);
    border-left: 3px solid var(--acento);
    border-radius: var(--radio);
    background: var(--superficie);
  }
  .activa {
    display: grid;
    grid-template-columns: 64px 1fr auto;
    gap: 16px;
    align-items: center;
    padding: 12px;
    border: 1px solid var(--borde);
    border-radius: var(--radio-grande);
    background: var(--superficie);
  }
  .portada {
    width: 64px;
    padding: 0;
    border: 0;
    background: none;
    border-radius: var(--radio);
    overflow: hidden;
  }
  .portada:hover:not(:disabled) {
    background: none;
  }
  .cuerpo {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .cuerpo strong {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  progress {
    width: 100%;
    height: 6px;
  }
  .acciones {
    display: flex;
    gap: 8px;
  }
  .detalle {
    color: var(--texto-suave);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  .lista,
  .grupos,
  .episodios {
    list-style: none;
    margin: 12px 0 0;
    padding: 0;
    display: grid;
    gap: 8px;
  }
  .fila {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .nombre {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .motivo {
    color: var(--error);
    font-size: 0.875rem;
  }
  .motivo.suave {
    color: var(--texto-suave);
  }
  .en-cola {
    display: flex;
    align-items: center;
    gap: 12px;
    margin: 12px 0 0;
    color: var(--texto-suave);
  }
  .etiqueta {
    padding: 1px 6px;
    border: 1px solid var(--borde-control);
    border-radius: 4px;
    font-size: 0.75rem;
    color: var(--texto-suave);
  }
  .visto {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #3ecf72;
  }
  .grupo {
    padding: 10px 12px;
    border: 1px solid var(--borde);
    border-radius: var(--radio-grande);
    background: var(--superficie);
  }
  .cabeza {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .cabeza .portada {
    width: 44px;
  }
  .desplegar {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    padding: 4px 8px;
    border: 0;
    background: none;
    text-align: left;
  }
  .desplegar strong {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .episodios {
    margin-left: 56px;
    padding-top: 6px;
  }
</style>
