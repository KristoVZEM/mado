<script module lang="ts">
  /** Vive fuera de la instancia: al pasar de episodio la pantalla se remonta y debe seguir igual. */
  let pantallaCompleta = false;
  /** Fuera de la instancia por lo mismo: la pantalla se remonta en cada episodio y el aviso de datos es uno por sesión. */
  let avisoDatosDado = false;
</script>

<script lang="ts">
  import { onDestroy, onMount, untrack } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { textoDeError } from '../lib/errores.ts';
  import { abrir } from '../lib/navegacion.svelte.ts';
  import {
    alternarPausa,
    alternarSilencio,
    cambiarVolumen,
    cargar,
    cargarDescarga,
    detener,
    fijarVelocidad,
    fijarVolumen,
    reproductor,
    saltarAbsoluto,
    saltarRelativo,
  } from '../lib/reproductor.svelte.ts';
  import { crearCambioDeVideo, type EstadoVideo } from '../lib/cambioVideo.ts';
  import { crearGuardado } from '../lib/guardado.ts';
  import { VELOCIDADES, etiquetaVelocidad } from '../lib/velocidad.ts';
  import { estadoSiguiente } from '../lib/siguiente.ts';
  import { tocaPreparar } from '../lib/preparado.ts';
  import { preparado } from '../lib/preparadoApp.ts';
  import { funciones } from '../lib/sistema.ts';
  import { recordarServidor, resolverEpisodio } from '../lib/resolverEpisodio.ts';
  import { estaEsperandoDatos, fraccionAlmacenada } from '../lib/buffer.ts';
  import { fuentes } from '../lib/fuentes.ts';
  import { avisarFalloDeFuente, fuenteRecuperada, mensajeDeFalloDeFuente } from '../lib/fuente.svelte.ts';
  import SelectorServidor from '../lib/componentes/SelectorServidor.svelte';
  import BarraProgreso from '../lib/componentes/BarraProgreso.svelte';
  import BotonIntro from '../lib/componentes/BotonIntro.svelte';
  import LogoCargando from '../lib/componentes/LogoCargando.svelte';
  import ControlesTactiles from '../lib/componentes/ControlesTactiles.svelte';
  import { cambioDeCorte, introVisible, type TramoIntro } from '../lib/intro.ts';
  import { tramoDeIntro } from '../lib/aniskip.ts';
  import { ajustes, asegurarAjustes, guardarAjusteSilencioso } from '../lib/ajustes.svelte.ts';
  import { completarSiTermino } from '../lib/completar.ts';
  import { asegurarFilasDescargas, filaDe } from '../lib/descargas.svelte.ts';
  import { encolarDescargas } from '../lib/descargas.ts';
  import { decidirOrigen, type Origen, type OrigenPedido } from '../lib/origenReproduccion.ts';
  import { malIdDeSerie } from '../lib/malIdApp.ts';
  import {
    episodiosVistos,
    fijarEstado,
    guardarProgreso,
    marcarVisto,
    progresoDe,
    progresoDeSerie,
    seriesParaSync,
    vinculoConMedia,
    type SerieRef,
  } from '../lib/datos.ts';
  import { avisarCambio } from '../lib/sync.svelte.ts';
  import { alCerrar } from '../lib/cierre.ts';
  import { anterioresDe, esVisto, posicionDeRetoma } from '../lib/progreso.ts';
  import { formatearTiempo, tiempoDeDigito } from '../lib/saltos.ts';
  import type { Idioma, ResultadoBusqueda } from '../../../core/src/index.ts';

  let {
    anime,
    numeros,
    numero,
    idioma,
    origen: pedido,
  }: {
    anime: ResultadoBusqueda;
    numeros: number[];
    numero: number;
    idioma: Idioma;
    origen?: OrigenPedido;
  } = $props();

  const video = $state<EstadoVideo>({
    fase: 'cargando', mensaje: '', playable: null, cambiandoServidor: false, cambiandoIdioma: false,
  });
  /** Se reproduce el archivo descargado: no hay `playable` ni servidores. */
  let enLocal = $state(false);
  let origen = $state<Origen>({ tipo: 'stream', alternativaLocal: null });
  /** Si el streaming falla, la descarga del otro idioma que se puede ver en su lugar. */
  const alternativaLocal = $derived(origen.tipo === 'stream' ? origen.alternativaLocal : null);
  /** La descarga no se pudo abrir: el error ofrece el streaming y volver a descargar. */
  let falloLocal = $state(false);
  /** malId para el botón de intro cuando no hay `playable` (lo descargado). */
  let malIdLocal = $state<number | null | undefined>(undefined);
  let controlesVisibles = $state(true);
  let temporizador: ReturnType<typeof setTimeout> | undefined;
  let destruido = false;
  let yaSaltado = false;
  const serie: SerieRef = $derived({ aid: anime.aid, slug: anime.slug, titulo: anime.title });
  const guardado = crearGuardado({
    video: () => reproductor,
    guardar: (posicion, duracion) => guardarProgreso(serie, numero, posicion, duracion),
    // Deja listo el siguiente en 0:00 en la base. Si con este episodio se completa la serie, el estado cambia antes de
    // avisar a la sincronización.
    marcarVisto: async () => {
      await marcarVisto(serie, numero, siguiente, anterioresDe(numeros, numero));
      await completarSiTermino(serie, { local: async (aid) => (await seriesParaSync(aid))[0], fijarEstado });
      avisarCambio(serie.aid);
    },
    alFallar: falloDeDatos,
  });
  const cambio = crearCambioDeVideo(video, {
    idioma: () => idioma,
    posicion: () => reproductor.posicion,
    resolver: (i, excluidos, elegido) => resolverEpisodio(anime.slug, numero, i, excluidos, elegido),
    cargar,
    empezarEn: guardado.empezarEn,
    recordarServidor,
    alCambiarIdioma: (nuevo) => {
      // La pantalla se identifica por el número de episodio, así que esto no la remonta.
      abrir({ tipo: 'reproducir', anime, numeros, numero, idioma: nuevo });
      guardarAjusteSilencioso(`idioma:${anime.aid}`, nuevo);
    },
    avisar,
    viva: () => !destruido,
  });
  let aviso = $state('');
  let temporizadorAviso: ReturnType<typeof setTimeout> | undefined;
  let menuIdioma = $state(false);
  // Lo gestiona SelectorServidor; aquí se lee para el Esc y para no ocultar los controles con el menú abierto.
  let menuServidor = $state(false);
  let contenedorIdioma = $state<HTMLElement>();
  let menuVelocidad = $state(false);
  let contenedorVelocidad = $state<HTMLElement>();
  /** Se está arrastrando sobre la barra de posición. */
  let arrastrando = $state(false);
  /** El panel lateral abierto, solo con los controles táctiles. */
  let panel = $state<'velocidad' | 'episodios' | 'idioma' | null>(null);

  const siguiente = $derived.by<number | undefined>(() => {
    const i = numeros.indexOf(numero);
    return i >= 0 ? numeros[i + 1] : undefined;
  });

  const anterior = $derived.by<number | undefined>(() => {
    const i = numeros.indexOf(numero);
    return i > 0 ? numeros[i - 1] : undefined;
  });

  // Como Netflix: en los últimos segundos aparece el botón de siguiente episodio, que se rellena y,
  // un instante antes del final, pasa solo. No hay forma de desactivarlo.
  const proximo = $derived(
    video.fase === 'listo' && siguiente !== undefined
      ? estadoSiguiente(reproductor.posicion, reproductor.duracion)
      : null,
  );

  /** Cambia de episodio conservando idioma y pantalla completa; solo actúa una vez por pantalla. */
  function irAEpisodio(destino: number | undefined) {
    if (destino === undefined || yaSaltado) return;
    // Saltar de episodio no lo marca como visto: eso lo decide el umbral del 85 % (o el final del
    // vídeo). Si se avanza con ⏭ antes de llegar, el episodio queda a medias, no visto.
    yaSaltado = true;
    abrir({ tipo: 'reproducir', anime, numeros, numero: destino, idioma });
  }

  const irAlSiguiente = () => irAEpisodio(siguiente);
  const irAlAnterior = () => irAEpisodio(anterior);

  $effect(() => {
    if (proximo?.saltar && ajustes.siguienteAuto) irAlSiguiente();
  });

  // Cerca del final se busca ya el vídeo del siguiente, para que el cambio no espere a la fuente.
  const preparando = $derived(video.fase === 'listo' && tocaPreparar(reproductor.posicion, reproductor.duracion));
  $effect(() => {
    if (!preparando || siguiente === undefined) return;
    if (decidirOrigen(filaDe(anime.aid, siguiente), idioma, undefined).tipo === 'local') return;
    preparado.preparar(anime.slug, siguiente, idioma);
  });

  // Guarda mientras se reproduce (con límite) y marca visto al cruzar el umbral o al terminar.
  $effect(() => {
    const posicion = reproductor.posicion;
    const duracion = reproductor.duracion;
    const terminado = reproductor.terminado;
    if (video.fase !== 'listo') return;
    if (terminado || esVisto(posicion, duracion)) {
      // untrack: marcarVisto lee estado reactivo (serie, numeros...) que no debe volver a disparar este efecto.
      untrack(guardado.marcarVisto);
      return;
    }
    untrack(() => guardarAhora());
  });

  // Al pausar, guardar al momento.
  $effect(() => {
    if (reproductor.pausa) untrack(() => guardarAhora(true));
  });

  // mpv carga en segundo plano: un servidor que se cae o rechaza los segmentos avisa con end-file/error
  // cuando `cargar` ya devolvió. Sin esto la pantalla quedaría "lista" sin vídeo y sin mensaje.
  $effect(() => {
    // `cambiandoServidor` se lee aquí a propósito: si el servidor nuevo falla antes de que termine el cambio,
    // el efecto vuelve a correr al acabar y prueba el siguiente.
    if (reproductor.falloCarga && (video.fase === 'listo' || video.fase === 'cargando') && !video.cambiandoIdioma && !video.cambiandoServidor) {
      untrack(() => (enLocal ? fallarLocal('No se pudo abrir la descarga.') : void cambio.probarOtroServidor()));
    }
  });

  $effect(() => {
    if (reproductor.sinDecodificador && video.fase !== 'error' && !video.cambiandoIdioma && !video.cambiandoServidor) {
      untrack(() => {
        video.mensaje = 'Este móvil no puede reproducir el formato de este vídeo.';
        video.fase = 'error';
      });
    }
  });

  // El servidor se recuerda cuando mpv ya abrió el vídeo (conoce su duración), no al resolverlo.
  $effect(() => {
    if (video.fase !== 'listo' || !video.playable || !(reproductor.duracion > 0) || reproductor.falloCarga) return;
    untrack(cambio.videoAbierto);
  });

  // Tramo del opening según AniSkip (solo con el ajuste activo). Se pide una vez por corte del vídeo: la duración
  // de mpv puede variar un poco al cargar, y cambiar de servidor o de idioma puede traer otro corte.
  let tramoIntro = $state<TramoIntro | null>(null);
  let duracionIntro: number | null = null;
  $effect(() => {
    const duracion = reproductor.duracion;
    if (!ajustes.aniskipActivo || video.fase !== 'listo' || !(duracion > 0) || reproductor.falloCarga) return;
    const malId = enLocal ? malIdLocal : video.playable?.malId;
    if (malId == null) return;
    untrack(() => {
      if (!cambioDeCorte(duracionIntro, duracion)) return;
      duracionIntro = duracion;
      tramoIntro = null;
      void tramoDeIntro({ malId, episodio: numero, duracion }).then((t) => {
        // Si mientras tanto llegó otra duración, esta respuesta ya no vale.
        if (!destruido && duracionIntro === duracion) tramoIntro = t;
      });
    });
  });

  function saltarIntro() {
    if (tramoIntro) void saltarAbsoluto(tramoIntro.fin);
  }

  /** El primer fotograma ya puede verse. Hasta entonces manda el logo; después, una espera es la rueda sobre el vídeo. */
  let arrancado = $state(false);
  $effect(() => {
    if (video.fase === 'listo' && reproductor.duracion > 0) arrancado = true;
  });
  const arrancando = $derived(video.fase === 'cargando' || (video.fase === 'listo' && !arrancado));

  async function pedirEpisodios() {
    const [vistos, progresos, media] = await Promise.all([
      episodiosVistos(anime.aid),
      progresoDeSerie(anime.aid),
      // Solo pone los minutos: sin AniList la lista vale igual.
      vinculoConMedia(anime.aid).catch(() => null),
    ]);
    return { vistos, progresos, duracionMedia: media?.media?.duracion ?? null };
  }

  const esperando = $derived(
    video.fase === 'listo' &&
      (video.cambiandoServidor ||
        (reproductor.duracion <= 0 && !reproductor.falloCarga) ||
        estaEsperandoDatos({
          pausadoPorCache: reproductor.pausadoPorCache,
          saltando: reproductor.saltando,
          terminado: reproductor.terminado,
        })),
  );
  const fraccionDescargada = $derived(
    fraccionAlmacenada(reproductor.almacenadoHasta, reproductor.posicion, reproductor.duracion),
  );

  /** Retomar donde se dejó; si la base falla o no hay punto válido, se empieza en 0:00. */
  async function inicioGuardado(): Promise<number> {
    return posicionDeRetoma(
      await progresoDe(anime.aid, numero).catch((e) => {
        console.error(e);
        return null;
      }),
    );
  }

  /**
   * Abre el archivo descargado. `false` si no se pudo y hay que seguir por streaming; si la descarga se pidió a
   * propósito (pantalla Descargas), un fallo deja la pantalla en error con las salidas de `fallarLocal`.
   */
  async function empezarLocal(): Promise<boolean> {
    const inicio = await inicioGuardado();
    if (destruido) return true;
    try {
      await cargarDescarga(anime.aid, numero, inicio > 0 ? inicio : undefined);
    } catch (e) {
      console.error('descarga:', e);
      if (destruido) return true;
      if (pedido === 'local') {
        fallarLocal(`No se pudo abrir la descarga: ${textoDeError(e)}`);
        return true;
      }
      avisar('No se pudo abrir la descarga; se ve en streaming.');
      return false;
    }
    if (destruido) return true;
    enLocal = true;
    guardado.empezarEn(inicio);
    video.fase = 'listo';
    guardarAjusteSilencioso(`idioma:${anime.aid}`, idioma);
    mostrarControles();
    // Solo para el botón de intro: sale de la caché de la ficha y, si no está, de la fuente con prioridad baja.
    if (ajustes.aniskipActivo) {
      void malIdDeSerie(anime.slug).then((m) => {
        if (!destruido) malIdLocal = m;
      });
    }
    return true;
  }

  function fallarLocal(texto: string) {
    video.mensaje = texto;
    falloLocal = true;
    video.fase = 'error';
  }

  /** El mismo episodio, por otro camino: la pantalla se remonta (cambia el `origen` del destino). */
  function verPor(nuevo: OrigenPedido, idiomaNuevo: Idioma = idioma) {
    abrir({ tipo: 'reproducir', anime, numeros, numero, idioma: idiomaNuevo, origen: nuevo });
  }

  async function volverADescargar() {
    try {
      await encolarDescargas(serie, [numero], filaDe(anime.aid, numero)?.idioma ?? idioma, true);
      video.mensaje = 'Puesto en la cola de descargas.';
      falloLocal = false;
    } catch (e) {
      video.mensaje = `No se pudo volver a descargar: ${textoDeError(e)}`;
    }
  }

  onMount(async () => {
    try {
      await asegurarAjustes();
      await asegurarFilasDescargas();
      if (destruido) return;
      origen = decidirOrigen(filaDe(anime.aid, numero), idioma, pedido);
      if (origen.tipo === 'local' && (await empezarLocal())) return;
      const p = await resolverEpisodio(anime.slug, numero, idioma);
      if (destruido) return;
      video.playable = p;
      fuenteRecuperada();
      const inicio = await inicioGuardado();
      if (destruido) return;
      await cargar(p, inicio > 0 ? inicio : undefined);
      if (destruido) return;
      guardado.empezarEn(inicio);
      video.fase = 'listo';
      guardarAjusteSilencioso(`idioma:${anime.aid}`, idioma);
      mostrarControles();
    } catch (e) {
      console.error(e);
      video.mensaje = mensajeDeFalloDeFuente(e);
      // Se intentó la descarga antes y tampoco se pudo: se dice y se ofrece bajarla de nuevo.
      if (origen.tipo === 'local') {
        video.mensaje = `No se pudo abrir la descarga. ${video.mensaje}`;
        falloLocal = true;
      }
      video.fase = 'error';
      // Solo cuenta si es de la fuente (formato, red o desafío); un fallo de mpv lo ignora `registrarFallo`.
      avisarFalloDeFuente(e, anime.slug);
    }
  });

  /** Al esconderse la app: en el móvil es el último momento seguro, porque Android puede cerrarla sin avisar. */
  function alCambiarVisibilidad() {
    if (document.hidden) void guardarAhora(true);
  }

  // Al cerrar la ventana con la X se espera a que el progreso quede guardado (con tope de tiempo).
  const quitarAlCerrar = alCerrar(() => guardarAhora(true));

  onDestroy(() => {
    quitarAlCerrar();
    destruido = true;
    clearTimeout(temporizador);
    clearTimeout(temporizadorAviso);
    guardarAhora(true);
    void detener();
  });

  function mostrarControles() {
    controlesVisibles = true;
    clearTimeout(temporizador);
    temporizador = setTimeout(() => {
      if (!reproductor.pausa && !menuIdioma && !menuVelocidad && !menuServidor && !panel && !arrastrando) controlesVisibles = false;
    }, 3000);
  }

  function alternarControles() {
    if (!controlesVisibles) return mostrarControles();
    clearTimeout(temporizador);
    controlesVisibles = false;
  }

  async function alternarPantallaCompleta() {
    if (!funciones.controlesDeEscritorio) return;
    // Se pregunta a la ventana en vez de fiarse de lo recordado: al cerrar a la bandeja desde aquí se sale de
    // la pantalla completa sin pasar por esta pantalla.
    const ventana = getCurrentWindow();
    pantallaCompleta = !(await ventana.isFullscreen().catch(() => pantallaCompleta));
    await ventana.setFullscreen(pantallaCompleta);
  }

  function avisar(texto: string) {
    aviso = texto;
    clearTimeout(temporizadorAviso);
    temporizadorAviso = setTimeout(() => (aviso = ''), 5000);
  }

  /** Los datos nunca bloquean la reproducción: se registra el fallo y se avisa una sola vez. */
  function falloDeDatos(e: unknown) {
    console.error(e);
    if (avisoDatosDado || destruido) return;
    avisoDatosDado = true;
    avisar('No se pudo guardar el progreso de este episodio.');
  }

  function guardarAhora(forzar = false): Promise<void> {
    return video.fase === 'listo' ? guardado.guardar(forzar) : Promise.resolve();
  }

  function elegirServidor(nombre: string, delEpisodio: string[]) {
    menuServidor = false;
    void cambio.elegirServidor(nombre, delEpisodio);
  }

  /** Cambia SUB/DUB conservando el segundo; si el idioma nuevo falla, el vídeo actual sigue. */
  async function elegirIdioma(nuevo: Idioma) {
    menuIdioma = false;
    if (nuevo === idioma || video.cambiandoIdioma) return;
    // Entrar en lo descargado o salir de ello es otro camino: se guarda el segundo y se remonta la pantalla.
    const haciaLocal = decidirOrigen(filaDe(anime.aid, numero), nuevo, undefined).tipo === 'local';
    // Con el mismo `origen` la pantalla no se remontaría (Descargas abre siempre con el idioma de la fila: no pasa).
    if ((enLocal || haciaLocal) && (haciaLocal ? 'local' : 'stream') !== pedido) {
      video.cambiandoIdioma = true;
      await guardarAhora(true);
      guardarAjusteSilencioso(`idioma:${anime.aid}`, nuevo);
      verPor(haciaLocal ? 'local' : 'stream', nuevo);
      return;
    }
    await cambio.elegirIdioma(nuevo);
  }

  function alClicFuera(e: PointerEvent) {
    if (menuIdioma && contenedorIdioma && !contenedorIdioma.contains(e.target as Node)) menuIdioma = false;
    if (menuVelocidad && contenedorVelocidad && !contenedorVelocidad.contains(e.target as Node)) {
      menuVelocidad = false;
    }
  }

  function volver() {
    // Pasar al siguiente episodio mantiene la pantalla completa; salir a la ficha la quita.
    if (pantallaCompleta) {
      pantallaCompleta = false;
      void getCurrentWindow().setFullscreen(false);
    }
    abrir({ tipo: 'ficha', anime });
  }

  /**
   * La barra espaciadora pausa en `keydown`; si el foco está en un botón, el navegador además lo
   * pulsa al soltarla y desharía la pausa. Cancelar el `keyup` evita esa segunda acción.
   */
  function soltarTecla(e: KeyboardEvent) {
    if (e.code === 'Space') e.preventDefault();
  }

  function pausarDesdeImagen() {
    void alternarPausa();
    mostrarControles();
  }

  function teclas(e: KeyboardEvent) {
    if (e.code === 'Escape') {
      // Esc cierra primero cualquier desplegable abierto; solo sin ninguno vuelve a la ficha.
      if (menuIdioma || menuVelocidad || menuServidor) {
        menuIdioma = false;
        menuVelocidad = false;
        menuServidor = false;
      } else volver();
      return;
    }
    if (video.fase !== 'listo') return;
    // Con Ctrl o Alt la tecla es de otro (Ctrl+K, Alt+F4): no es un atajo del reproductor.
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    switch (e.code) {
      case 'Space':
        e.preventDefault();
        void alternarPausa();
        break;
      case 'ArrowLeft':
        e.preventDefault();
        void saltarRelativo(-ajustes.saltoCorto);
        break;
      case 'ArrowRight':
        e.preventDefault();
        void saltarRelativo(ajustes.saltoCorto);
        break;
      case 'ArrowUp':
        e.preventDefault();
        void cambiarVolumen(1);
        break;
      case 'ArrowDown':
        e.preventDefault();
        void cambiarVolumen(-1);
        break;
      case 'KeyM':
        void alternarSilencio();
        break;
      case 'KeyS':
        void saltarRelativo(ajustes.saltoLargo);
        break;
      case 'KeyF':
        void alternarPantallaCompleta();
        break;
      case 'KeyN':
        irAlSiguiente();
        break;
      case 'KeyP':
        irAlAnterior();
        break;
      default: {
        // 0-9: salta a esa décima del episodio (5 = la mitad).
        const destino = tiempoDeDigito(e.code, reproductor.duracion);
        if (destino === null) return;
        e.preventDefault();
        void saltarAbsoluto(destino);
      }
    }
    mostrarControles();
  }
</script>

<svelte:window
  onkeydown={teclas}
  onkeyup={soltarTecla}
  onmousemove={funciones.tactil ? undefined : mostrarControles}
  onpointerdown={alClicFuera}
/>
<svelte:document onvisibilitychange={alCambiarVisibilidad} />

<div class={['reproductor', { transparente: video.fase === 'listo' && !arrancando, 'sin-cursor': video.fase === 'listo' && !controlesVisibles }]}>
  {#if arrancando}
    <LogoCargando />
    {#if !reproductor.flotante}
      <button class="volver-cargando" aria-label="Volver" onclick={volver}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 12H5M11 6l-6 6 6 6" /></svg>
      </button>
    {/if}
  {/if}

  {#if video.fase === 'error'}
    <div class="centro">
      <p class="error">{video.mensaje}</p>
      {#if falloLocal}
        <button onclick={() => verPor('stream')}>Ver en streaming</button>
        <button onclick={volverADescargar}>Volver a descargar</button>
      {:else if alternativaLocal}
        <button onclick={() => verPor('local', alternativaLocal ?? idioma)}>Ver la descarga ({alternativaLocal})</button>
      {/if}
      <button onclick={volver}>Volver</button>
    </div>
  {/if}

  {#if video.fase === 'listo' && !arrancando && !reproductor.flotante}
    {#if funciones.tactil}
      <ControlesTactiles
        aid={anime.aid}
        titulo={anime.title}
        {numeros}
        {numero}
        {siguiente}
        {idioma}
        servidor={video.playable?.servidor}
        calidad={video.playable?.calidad}
        clave={`${numero}:${idioma}`}
        pedirServidores={() => fuentes.servidores(anime.slug, numero, idioma)}
        {pedirEpisodios}
        difuminar={ajustes.difuminarMiniaturas}
        posicion={reproductor.posicion}
        duracion={reproductor.duracion}
        almacenado={fraccionDescargada}
        pausa={reproductor.pausa}
        velocidad={reproductor.velocidad}
        saltoCorto={ajustes.saltoCorto}
        saltoLargo={ajustes.saltoLargo}
        visibles={controlesVisibles || reproductor.terminado}
        terminado={reproductor.terminado}
        esperando={esperando || video.cambiandoIdioma}
        ocupado={video.cambiandoServidor || video.cambiandoIdioma}
        bind:panel
        bind:arrastrando
        alAlternarControles={alternarControles}
        alUsar={mostrarControles}
        alVolver={volver}
        alPausar={() => void alternarPausa()}
        alSaltar={(t) => void saltarRelativo(t)}
        alIrA={(t) => void saltarAbsoluto(t)}
        alCambiarEpisodio={irAEpisodio}
        alElegirVelocidad={(v) => fijarVelocidad(v).catch((e) => console.error('no se pudo cambiar la velocidad', e))}
        alElegirServidor={elegirServidor}
        alElegirIdioma={(i) => void elegirIdioma(i)}
      />
    {:else}
      <!-- Superficie transparente sobre el vídeo: un clic en la imagen pausa o reanuda. -->
      <button class="superficie" tabindex="-1" aria-label="Pausar o reanudar" onclick={pausarDesdeImagen} ondblclick={alternarPantallaCompleta}></button>
    {/if}

    {#if esperando || (funciones.tactil && video.cambiandoIdioma)}
      <div class="espera" role="status" aria-label="Cargando el vídeo"><span class="rueda"></span></div>
    {/if}

    {#if reproductor.terminado}
      <div class={['centro fondo', { tactil: funciones.tactil }]}>
        <p>Fin del episodio {numero}</p>
        {#if siguiente !== undefined}
          <button onclick={irAlSiguiente}>Siguiente episodio ({siguiente})</button>
        {/if}
        <button onclick={volver}>Volver a la ficha</button>
      </div>
    {/if}

    {#if !funciones.tactil}
      <header class={['barra arriba', { oculta: !controlesVisibles }]}>
        <button onclick={volver}>← Volver</button>
        <span>{anime.title} · Ep. {numero}</span>
        {#if video.cambiandoIdioma}<span>Cambiando de idioma…</span>{/if}
      </header>
    {/if}

    <!-- Al terminar, en Android los controles siguen a la vista y el aviso de fin ya trae este botón. -->
    {#if proximo?.visible && siguiente !== undefined && !(funciones.tactil && reproductor.terminado)}
      <button class={['siguiente', { alto: controlesVisibles }]} onclick={irAlSiguiente}>
        <span class="relleno-siguiente" style:width="{ajustes.siguienteAuto ? proximo.progreso * 100 : 0}%"></span>
        <span class="texto-siguiente">Siguiente episodio ({siguiente}) ▸</span>
      </button>
    {/if}

    <BotonIntro visible={introVisible(reproductor.posicion, tramoIntro)} alto={controlesVisibles} alSaltar={saltarIntro} />

    {#if !funciones.tactil}
      <footer class={['barra abajo', { oculta: !controlesVisibles }]}>
        <BarraProgreso
          posicion={reproductor.posicion}
          duracion={reproductor.duracion}
          almacenado={fraccionDescargada}
          alSaltar={(t) => void saltarAbsoluto(t)}
          bind:arrastrando
        />
        <div class="botones">
          <button
            onclick={irAlAnterior}
            disabled={anterior === undefined}
            aria-label="Episodio anterior"
            title={anterior === undefined ? 'No hay episodio anterior' : `Episodio ${anterior}`}>⏮</button
          >
          <button onclick={() => saltarRelativo(-ajustes.saltoCorto)}>−{ajustes.saltoCorto}</button>
          <button onclick={alternarPausa}>{reproductor.pausa ? '▶' : '⏸'}</button>
          <button onclick={() => saltarRelativo(ajustes.saltoCorto)}>+{ajustes.saltoCorto}</button>
          <!-- Salto largo (85 s por defecto) con un símbolo, como el botón de Ukiku: una flecha que pasa por encima. -->
          <button
            class="salto-largo"
            onclick={() => saltarRelativo(ajustes.saltoLargo)}
            aria-label={`Avanzar ${ajustes.saltoLargo} segundos`}
            ><svg viewBox="0 0 24 24" aria-hidden="true"
              ><path d="M3 15a8 8 0 0 1 16 0" /><path d="M16 12l3 3 3-3" /><circle cx="11" cy="17" r="2" /></svg
            ></button
          >
          <button
            onclick={irAlSiguiente}
            disabled={siguiente === undefined}
            aria-label="Episodio siguiente"
            title={siguiente === undefined ? 'No hay episodio siguiente' : `Episodio ${siguiente}`}>⏭</button
          >
          <span class="tiempo">{formatearTiempo(reproductor.posicion)} / {formatearTiempo(reproductor.duracion)}</span>
          {#if funciones.controlesDeEscritorio}
            <button onclick={alternarSilencio} aria-label={reproductor.silencio ? 'Quitar silencio' : 'Silenciar'}>
              {reproductor.silencio || reproductor.volumen === 0 ? '🔇' : '🔊'}
            </button>
            <input
              class="volumen"
              type="range"
              min="0"
              max="100"
              step="5"
              aria-label="Volumen"
              value={reproductor.silencio ? 0 : reproductor.volumen}
              oninput={(e) => fijarVolumen(Number(e.currentTarget.value))}
            />
          {/if}
          <div class="menu-velocidad" bind:this={contenedorVelocidad}>
            <button
              aria-haspopup="menu"
              aria-expanded={menuVelocidad}
              aria-label="Velocidad de reproducción"
              onclick={() => (menuVelocidad = !menuVelocidad)}>{etiquetaVelocidad(reproductor.velocidad)} ▾</button
            >
            {#if menuVelocidad}
              <div class="opciones" role="menu">
                {#each VELOCIDADES as v (v)}
                  <button
                    role="menuitemradio"
                    aria-checked={v === reproductor.velocidad}
                    class={{ activo: v === reproductor.velocidad }}
                    onclick={() => {
                      menuVelocidad = false;
                      fijarVelocidad(v).catch((e) => console.error('no se pudo cambiar la velocidad', e));
                    }}>{v === reproductor.velocidad ? '✓ ' : ''}{etiquetaVelocidad(v)}</button
                  >
                {/each}
              </div>
            {/if}
          </div>
          {#if video.playable?.servidor}
            <SelectorServidor
              servidor={video.playable.servidor}
              calidad={video.playable.calidad}
              clave={`${numero}:${idioma}`}
              pedirServidores={() => fuentes.servidores(anime.slug, numero, idioma)}
              alElegir={elegirServidor}
              ocupado={video.cambiandoServidor || video.cambiandoIdioma}
              bind:abierto={menuServidor}
            />
          {:else if enLocal}
            <span class="servidor" title="Reproduciendo el archivo descargado">Descargado</span>
          {/if}
          <div class="menu-idioma" bind:this={contenedorIdioma}>
            <button
              aria-haspopup="menu"
              aria-expanded={menuIdioma}
              disabled={video.cambiandoIdioma}
              onclick={() => (menuIdioma = !menuIdioma)}>{idioma} ▾</button
            >
            {#if menuIdioma}
              <div class="opciones" role="menu">
                {#each ['SUB', 'DUB'] as const as i (i)}
                  <button
                    role="menuitemradio"
                    aria-checked={i === idioma}
                    class={{ activo: i === idioma }}
                    onclick={() => elegirIdioma(i)}>{i === idioma ? '✓ ' : ''}{i}</button
                  >
                {/each}
              </div>
            {/if}
          </div>
          {#if funciones.controlesDeEscritorio}<button onclick={alternarPantallaCompleta}>⛶</button>{/if}
        </div>
      </footer>
    {/if}
  {/if}

  {#if aviso && video.fase !== 'error' && !reproductor.flotante}
    <div class="aviso" role="status">{aviso}</div>
  {/if}
</div>

<style>
  .reproductor {
    position: fixed;
    inset: 0;
    background: #000;
    color: #fff;
  }
  /* Con el vídeo en marcha, el fondo es transparente para ver el mpv que hay detrás. */
  .reproductor.transparente {
    background: transparent;
  }
  .reproductor.sin-cursor {
    cursor: none;
  }
  /* Los controles del reproductor llevan su propio tamaño: no heredan el alto mínimo de los botones de las pantallas. */
  :global(:where(:root:not([data-tactil]))) .reproductor :global(button) {
    min-height: 0;
  }
  .superficie {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    padding: 0;
    border: 0;
    background: transparent;
    appearance: none;
    cursor: inherit;
  }
  /* Gana al `button:hover:not(:disabled)` global (app.css), que si no pinta la capa de gris. */
  .superficie:hover:not(:disabled) {
    background: transparent;
  }
  .siguiente {
    position: absolute;
    right: 24px;
    bottom: 28px;
    overflow: hidden;
    padding: 12px 22px;
    border: 1px solid rgba(255, 255, 255, 0.55);
    background: rgba(0, 0, 0, 0.3);
    color: rgba(255, 255, 255, 0.85);
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.9);
    transition: bottom 0.2s, background 0.15s, color 0.15s;
  }
  /* Con los controles a la vista se sube para no taparlos. */
  .siguiente.alto {
    bottom: 110px;
  }
  /* Los controles táctiles ocupan más por abajo: la barra y la fila de botones. */
  :global([data-tactil]) .siguiente.alto {
    bottom: calc(var(--borde-abajo) + 116px);
  }
  /* Al pasar el cursor se vuelve más sólido, para que se lea bien antes de pulsarlo. */
  .siguiente:hover:not(:disabled) {
    background: rgba(0, 0, 0, 0.6);
    color: #fff;
  }
  .relleno-siguiente {
    position: absolute;
    inset: 0 auto 0 0;
    background: rgba(255, 255, 255, 0.25);
  }
  .texto-siguiente {
    position: relative;
    font-weight: 600;
  }
  /* En el mismo sitio que la flecha de los controles: al aparecer ellos no salta. */
  .volver-cargando {
    position: absolute;
    top: calc(var(--borde-arriba) + 6px);
    left: 24px;
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    padding: 0;
    border: 0;
    background: none;
  }
  .volver-cargando svg {
    width: 26px;
    height: 26px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .centro {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .centro.fondo {
    background: rgba(0, 0, 0, 0.7);
  }
  /* Los controles táctiles van debajo y ya oscurecen la imagen: la barra se puede seguir usando para volver atrás. */
  .centro.tactil {
    background: none;
    pointer-events: none;
  }
  .centro.tactil button {
    min-height: 48px;
    pointer-events: auto;
  }
  .barra {
    position: absolute;
    left: 0;
    right: 0;
    padding: 10px 16px;
    display: flex;
    gap: 12px;
    align-items: center;
    transition: opacity 0.2s;
  }
  .barra.oculta {
    opacity: 0;
    pointer-events: none;
  }
  .arriba {
    top: 0;
    background: linear-gradient(rgba(0, 0, 0, 0.8), transparent);
  }
  .abajo {
    bottom: 0;
    flex-direction: column;
    align-items: stretch;
    background: linear-gradient(transparent, rgba(0, 0, 0, 0.85));
  }
  .botones {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .salto-largo {
    display: inline-grid;
    place-items: center;
  }
  .salto-largo svg {
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .salto-largo circle {
    fill: currentColor;
    stroke: none;
  }
  .tiempo {
    margin-left: auto;
    margin-right: 8px;
    font-variant-numeric: tabular-nums;
  }
  input.volumen {
    width: 110px;
  }
  /* Rueda de espera: aparece con medio segundo de retraso para no parpadear en cada salto corto. */
  .espera {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    pointer-events: none;
    opacity: 0;
    animation: aparecer 0.2s 0.5s forwards;
  }
  .rueda {
    width: 56px;
    height: 56px;
    border: 4px solid rgba(255, 255, 255, 0.25);
    border-top-color: #fff;
    border-radius: 50%;
    filter: drop-shadow(0 1px 4px rgba(0, 0, 0, 0.8));
    animation: girar 0.9s linear infinite;
  }
  @keyframes aparecer {
    to {
      opacity: 1;
    }
  }
  @keyframes girar {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .rueda {
      animation-duration: 4s;
    }
  }
  .menu-idioma,
  .menu-velocidad {
    position: relative;
  }
  .servidor {
    padding: 4px 10px;
    border: 1px solid rgba(255, 255, 255, 0.35);
    border-radius: 6px;
    font-size: 13px;
    opacity: 0.85;
  }
  .opciones {
    position: absolute;
    bottom: 100%;
    right: 0;
    margin-bottom: 6px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px;
    background: rgba(0, 0, 0, 0.92);
    border: 1px solid #666;
    border-radius: 6px;
  }
  .opciones button.activo {
    border-color: #fff;
    font-weight: 700;
  }
  .aviso {
    position: absolute;
    top: 64px;
    left: 50%;
    transform: translateX(-50%);
    padding: 8px 14px;
    background: rgba(0, 0, 0, 0.85);
    border: 1px solid #c66;
    border-radius: 6px;
  }
</style>
