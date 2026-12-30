<script lang="ts">
  import { onMount } from 'svelte';
  import Esqueleto from '../lib/componentes/Esqueleto.svelte';
  import Portada from '../lib/componentes/Portada.svelte';
  import { portadaGrande, urlCaptura, urlPortada } from '../lib/imagenes.ts';
  import { urlFondoTmdb, urlLogoTmdb } from '../lib/tmdb.ts';
  import { imagenesTmdb } from '../lib/tmdbServicio.ts';
  import { cargarEpisodios as cargarEpisodiosDeApp } from '../lib/episodiosApp.ts';
  import { textoDeError } from '../lib/errores.ts';
  import { abrir, buscarEnCatalogo, cerrarSuperior, marcaNavegacion } from '../lib/navegacion.svelte.ts';
  import {
    alternarFavorito,
    desmarcarVisto,
    episodiosVistos,
    esFavorito,
    estadoSerie,
    fijarEstado,
    leerAjuste,
    marcarVisto,
    progresoDeSerie,
    seriesParaSync,
    vinculoConMedia,
    type FilaTmdb,
    type VinculoConMedia,
  } from '../lib/datos.ts';
  import { asegurarVinculo, elegirVinculo, refrescarSiHaceFalta } from '../lib/anilistServicio.ts';
  import { esDudoso, textoProximo } from '../lib/anilist.ts';
  import EpisodiosFicha from '../lib/componentes/EpisodiosFicha.svelte';
  import MenuDescargar from '../lib/componentes/MenuDescargar.svelte';
  import { colaDescargas } from '../lib/descargas.svelte.ts';
  import { imagenArriba, pantalla } from '../lib/pantalla.svelte.ts';
  import { funciones } from '../lib/sistema.ts';
  import { encolarDescargas, reanudarDescarga, type FilaDescarga } from '../lib/descargas.ts';
  import EscogerObra from '../lib/componentes/EscogerObra.svelte';
  import ObrasFicha, { type ObraTarjeta } from '../lib/componentes/ObrasFicha.svelte';
  import { destinoDeObra } from '../lib/destinoObra.ts';
  import { depsDestino } from '../lib/destinoObraApp.ts';
  import { filtrarRecomendaciones } from '../lib/recomendaciones.ts';
  import { recomendacionesDe } from '../lib/recomendacionesApp.ts';
  import { nombreRelacion } from '../lib/relaciones.ts';
  import { revisarPartesDe } from '../lib/partesApp.ts';
  import Menu from '../lib/componentes/Menu.svelte';
  import { ajustes, asegurarAjustes } from '../lib/ajustes.svelte.ts';
  import { avisarFalloDeFuente, fuenteRecuperada, mensajeDeFalloDeFuente } from '../lib/fuente.svelte.ts';
  import { ordenarEpisodios } from '../lib/ajustes.ts';
  import { idiomaGuardado } from '../lib/continuar.ts';
  import { completarSiTermino } from '../lib/completar.ts';
  import { anterioresDe } from '../lib/progreso.ts';
  import { episodioPrincipal, textoPrincipal, type ProgresoEp } from '../lib/episodiosFicha.ts';
  import { alBajarCambios, avisarCambio, cargarCuenta, sync } from '../lib/sync.svelte.ts';
  import { ESTADOS, nombreEstado } from '../lib/biblioteca.ts';
  import {
    type Ficha,
    type Idioma,
    type MediaAnilist,
    type ResultadoBusqueda,
  } from '../../../core/src/index.ts';

  let { anime }: { anime: ResultadoBusqueda } = $props();

  let ficha = $state<Ficha | null>(null);
  let tmdb = $state<FilaTmdb | null>(null);
  let logoFallido = $state(false);
  let cargando = $state(true);
  let error = $state('');
  let idioma = $state<Idioma>('SUB');
  let vistos = $state(new Set<number>());
  let progresos = $state<ProgresoEp[]>([]);

  // Biblioteca: solo se ofrece si se pudo leer al abrir. `estado` 0 = Ninguno.
  let bibliotecaOk = $state(false);
  let estado = $state(0);
  let favorito = $state(false);
  let guardando = $state(false);
  let avisoBiblioteca = $state('');

  // AniList: todo opcional. Si falla o no hay red, la Ficha funciona igual sin estos datos.
  let vinculo = $state<VinculoConMedia | null>(null);
  let candidatos = $state<MediaAnilist[]>([]);
  let preguntaDescartada = $state(false);
  const media = $derived(vinculo?.media ?? null);
  const dudoso = $derived(vinculo ? esDudoso(vinculo.vinculo) : false);
  const opcionesObra = $derived([...(media ? [media] : []), ...candidatos]);
  const textoPlano = (t: string) => t.replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim();

  async function cargarAniList() {
    try {
      const estadoV = await asegurarVinculo(serie, {
        anio: ficha?.anio ?? null,
        episodios: numeros.length || null,
        malId: ficha?.malId ?? null,
      });
      // Lo guardado se enseña ya; si está caducado, lo nuevo lo sustituye al llegar.
      vinculo = estadoV.actual;
      candidatos = estadoV.candidatos;
      if (vinculo?.media) void cargarTmdb(vinculo.media);
      const fresco = await refrescarSiHaceFalta(estadoV.actual, serie.titulo);
      // Si mientras tanto se eligió otra obra, manda la elegida.
      if (fresco !== estadoV.actual && fresco?.vinculo.anilistId === vinculo?.vinculo.anilistId) vinculo = fresco;
    } catch (e) {
      console.error(e);
    }
  }

  /** Si animeav1 junta aquí varias obras de AniList, guarda el reparto y sincroniza la serie con todas. */
  async function mirarPartes(f: Ficha) {
    if (!vinculo?.media || dudoso) return;
    if (await revisarPartesDe(anime.aid, vinculo.media, f)) avisarCambio(anime.aid);
  }

  /** Fondo y logo de TMDB: opcionales, llegan cuando llegan y no bloquean nada. */
  async function cargarTmdb(m: MediaAnilist) {
    tmdb = await imagenesTmdb(m);
    logoFallido = false;
  }

  async function elegir(m: MediaAnilist) {
    try {
      await elegirVinculo(serie, m);
      vinculo = await vinculoConMedia(anime.aid);
      candidatos = [];
      tmdb = null;
      if (vinculo?.media) void cargarTmdb(vinculo.media);
      if (ficha) void mirarPartes(ficha);
    } catch (e) {
      console.error(e);
    }
  }

  /** Relacionadas, con su tipo («Secuela», «Precuela»…) como etiqueta. */
  const relacionadas = $derived<ObraTarjeta[]>(
    (media?.relaciones ?? []).map((r) => ({ anilistId: r.anilistId, titulo: r.titulo, portada: r.portada, etiqueta: nombreRelacion(r.tipo) })),
  );
  /** «Si te gustó esta…»: lo que recomienda la comunidad de AniList, sin la propia obra ni las relacionadas. */
  let recomendadas = $state<ObraTarjeta[]>([]);
  let obraRecomendada: number | null = null;
  $effect(() => {
    const m = media;
    // Los mismos datos más nuevos no vacían la sección: parpadearía.
    if (m?.anilistId !== obraRecomendada) recomendadas = [];
    obraRecomendada = m?.anilistId ?? null;
    if (!m) return;
    let vigente = true;
    recomendacionesDe(m.anilistId).then(
      (recs) => {
        if (vigente) recomendadas = filtrarRecomendaciones(recs, m);
      },
      // Son opcionales: sin red o si AniList falla, la sección no sale y nada más.
      (e) => console.error('recomendaciones', e instanceof Error ? e.name : e),
    );
    return () => {
      vigente = false;
    };
  });
  /** Aviso de cada sección al pulsar una obra (p. ej. «es esta misma serie»). */
  let avisoObras = $state<{ seccion: 'relacionadas' | 'recomendadas'; texto: string } | null>(null);

  /**
   * Abre una obra de AniList (relacionada o recomendada): si ya se sabe dónde está, directo; si comparte malId con esta
   * serie, avisa de que es la misma (AniList parte lo que animeav1 junta); si no, la resuelve por título y malId. Sin
   * coincidencia, busca el título en el Catálogo.
   */
  let resolviendoObra = false;
  async function abrirObra(o: ObraTarjeta, seccion: 'relacionadas' | 'recomendadas') {
    if (resolviendoObra) return;
    resolviendoObra = true;
    const marca = marcaNavegacion();
    const buscando = `Buscando «${o.titulo}» en animeav1…`;
    avisoObras = { seccion, texto: buscando };
    try {
      const destino = await destinoDeObra(o, { aid: anime.aid, malId: ficha?.malId ?? media?.malId ?? null }, depsDestino());
      // Si el usuario se movió mientras tanto (aunque haya vuelto), saltar ahora a otra parte sería una sorpresa.
      if (marcaNavegacion() !== marca) return;
      avisoObras = null;
      if (destino.tipo === 'ficha') {
        return abrir({ tipo: 'ficha', anime: { aid: destino.serie.aid, slug: destino.serie.slug, title: destino.serie.titulo } });
      }
      if (destino.tipo === 'misma') {
        avisoObras = { seccion, texto: `«${o.titulo}» es esta misma serie en animeav1.` };
        return;
      }
    } catch (e) {
      console.error(e);
      if (marcaNavegacion() !== marca) return;
      avisoObras = null;
    } finally {
      resolviendoObra = false;
      if (avisoObras?.texto === buscando) avisoObras = null;
    }
    buscarEnCatalogo(o.titulo);
  }

  let sinopsisAbierta = $state(false);
  let sinopsisEl = $state<HTMLElement | null>(null);
  /** Solo se ofrece «Mostrar más» si el texto de verdad se recorta. */
  let sinopsisRecorta = $state(false);
  const textoSinopsis = $derived(ficha?.synopsis || (media?.sinopsis ? textoPlano(media.sinopsis) : ''));
  $effect(() => {
    void textoSinopsis;
    const el = sinopsisEl;
    if (el && !sinopsisAbierta) sinopsisRecorta = el.scrollHeight > el.clientHeight + 1;
  });
  let filasAbiertas = $state<Record<string, boolean>>({});
  const MAX_CHIPS_FILA = 4;
  /** Géneros y estudio, en filas con su etiqueta. */
  const filas = $derived(
    [
      { nombre: 'Géneros', valores: ficha?.genres ?? [] },
      { nombre: 'Estudio', valores: media?.estudio ? [media.estudio] : [] },
    ].filter((f) => f.valores.length > 0),
  );

  const numeros = $derived(ficha ? ficha.episodes.map((e) => e.number).sort((a, b) => a - b) : []);
  /** «Próximo» según AniList, salvo que la lista de animeav1 ya tenga ese número. */
  const proximo = $derived(
    media ? textoProximo(media.siguienteEp, media.siguienteEn, Date.now() / 1000, numeros.at(-1) ?? null) : null,
  );
  /** Año, nota, formato y estado, como chips bajo el título. */
  const chips = $derived(
    [
      ficha?.anio ? String(ficha.anio) : null,
      media?.puntuacion != null ? `★ ${(media.puntuacion / 10).toFixed(1)}` : null,
      media?.formato ?? null,
      numeros.length > 0 ? `${numeros.length} episodios` : null,
      media?.duracion ? `${media.duracion} min` : null,
      ficha?.status || null,
      proximo ? `Próximo: ${proximo}` : null,
    ].filter((x): x is string => Boolean(x)),
  );
  /** Orden de la lista en pantalla; `numeros` se queda ascendente porque el reproductor calcula el siguiente con él. */
  const mostrados = $derived(ordenarEpisodios(numeros, ajustes.ordenDescendente));
  let avisoEpisodios = $state('');
  const progresoPorNumero = $derived(new Map(progresos.map((p) => [p.numero, p])));
  /** El episodio que ofrece el botón grande: el que dejaste a medias, el siguiente sin ver, o volver al primero. */
  const principal = $derived(episodioPrincipal(numeros, vistos, progresos));
  let fondosFallidos = $state<string[]>([]);
  let fondoListo = $state(false);
  const urlFondo = $derived(tmdb?.fondo ? urlFondoTmdb(tmdb.fondo) : null);
  /** Fondo de la cabecera: el de TMDB (16:9), si no el banner de AniList, si no una captura y, si no, el póster. */
  const fondo = $derived(
    [urlFondo, media?.banner ?? null, principal ? urlCaptura(anime.aid, principal.numero) : null, urlPortada(anime.aid)].find(
      (u) => u !== null && !fondosFallidos.includes(u),
    ) ?? null,
  );
  const logo = $derived(tmdb?.logo && !logoFallido ? urlLogoTmdb(tmdb.logo) : null);
  const serie = $derived({ aid: anime.aid, slug: anime.slug, titulo: ficha?.title || anime.title });

  /** Filas de descarga de esta serie por número (la cola global se mantiene al día sola). */
  const descargas = $derived(
    new Map<number, FilaDescarga>(colaDescargas.filas.filter((f) => f.aid === anime.aid).map((f) => [f.numero, f])),
  );
  const conFila = $derived(new Set(descargas.keys()));

  /** ⤓ de un episodio: sin fila lo pone en la cola en el idioma de la serie; con problema, lo reintenta. */
  async function descargarEpisodio(n: number) {
    avisoEpisodios = '';
    try {
      if (descargas.get(n)?.estado === 'error') await reanudarDescarga(anime.aid, n);
      else await encolarDescargas(serie, [n], idioma);
    } catch (e) {
      console.error(e);
      avisoEpisodios =
        e === 'otro_idioma'
          ? `Esta serie ya tiene descargas en ${idioma === 'SUB' ? 'DUB' : 'SUB'}. Usa «Descargar» para reemplazarlas.`
          : e === 'sin_carpeta'
            ? 'No se encuentra la carpeta de descargas.'
            : `No se pudo descargar: ${textoDeError(e)}`;
    }
  }

  onMount(async () => {
    if (!sync.cuenta) void cargarCuenta(); // para saber si la ayuda del «×» debe mencionar AniList
    // Los datos locales son accesorios: si fallan, la ficha funciona igual, sin ✓, en SUB y sin
    // estado ni favorito.
    const datos = Promise.all([
      episodiosVistos(anime.aid).catch(() => [] as number[]),
      leerAjuste(`idioma:${anime.aid}`).catch(() => null),
      asegurarAjustes(),
      progresoDeSerie(anime.aid).catch(() => [] as ProgresoEp[]),
    ]).then(([v, i, , p]) => {
      vistos = new Set(v);
      progresos = p;
      idioma = idiomaGuardado(i, ajustes.idiomaDefecto);
    });
    const biblioteca = Promise.all([estadoSerie(anime.aid), esFavorito(anime.aid)])
      .then(([e, f]) => {
        estado = e ?? 0;
        favorito = f;
        bibliotecaOk = true;
      })
      .catch((e) => console.error(e));
    await cargarEpisodios();
    await Promise.all([datos, biblioteca]);
  });

  /**
   * Carga los episodios con la caché primero: si ya se vio esta serie, la última lista guardada sale al instante y la
   * fresca de la fuente la sustituye al llegar. Si la fuente falla, la Ficha sigue con lo guardado (la lista, los datos de
   * AniList, estado, favorito y vistos) y lo avisa; sin nada guardado, ofrece reintentar. Los datos de AniList se
   * cargan en todo caso.
   */
  async function cargarEpisodios() {
    cargando = true;
    error = '';
    let aniList: Promise<void> | null = null;
    const r = await cargarEpisodiosDeApp(anime.slug, (f, origen) => {
      ficha = f;
      // Con la lista a la vista ya no hay nada que esperar; AniList (portada, notas) empieza sin esperar a la fuente.
      cargando = false;
      if (origen === 'cache' && !aniList) aniList = cargarAniList();
    });
    if (r.error === null) {
      fuenteRecuperada();
    } else {
      console.error(r.error);
      error = r.ficha ? `Se muestra la última lista guardada. ${mensajeDeFalloDeFuente(r.error)}` : mensajeDeFalloDeFuente(r.error);
      avisarFalloDeFuente(r.error, anime.slug);
    }
    cargando = false;
    if (!aniList && (ficha || vinculo === null)) aniList = cargarAniList();
    // Solo con la lista recién pedida: la guardada puede no tener los últimos episodios.
    const fresca = r.error === null ? r.ficha : null;
    if (fresca) void aniList?.then(() => mirarPartes(fresca));
  }

  /** Quita un episodio de los vistos; si falla, vuelve a ponerlo y avisa. */
  async function desmarcar(n: number) {
    const antes = vistos;
    vistos = new Set([...vistos].filter((x) => x !== n));
    avisoEpisodios = '';
    try {
      await desmarcarVisto(anime.aid, n);
    } catch (e) {
      console.error(e);
      vistos = antes;
      avisoEpisodios = `No se pudo quitar el episodio ${n} de los vistos: ${textoDeError(e)}`;
    }
  }

  /**
   * Marca el episodio `n` y todos los anteriores como vistos. Como al verlo en el reproductor, si con esto se
   * completa la serie el estado cambia antes de avisar a la sincronización. Al acabar relee la base: es la
   * fuente de verdad de lo visto y de lo que queda a medias.
   */
  async function marcarHasta(n: number) {
    avisoEpisodios = '';
    try {
      await marcarVisto(serie, n, undefined, anterioresDe(numeros, n));
      await completarSiTermino(serie, { local: async (aid) => (await seriesParaSync(aid))[0], fijarEstado });
      avisarCambio(serie.aid);
    } catch (e) {
      console.error(e);
      avisoEpisodios = `No se pudo marcar como vistos los episodios hasta el ${n}: ${textoDeError(e)}`;
    }
    await releerVistos();
  }

  /** Vuelve a leer de la base lo visto, lo que queda a medias y el estado. */
  async function releerVistos() {
    try {
      const [v, p, e] = await Promise.all([episodiosVistos(anime.aid), progresoDeSerie(anime.aid), estadoSerie(anime.aid)]);
      vistos = new Set(v);
      progresos = p;
      if (!guardando) estado = e ?? 0;
    } catch (e) {
      console.error(e);
    }
  }

  alBajarCambios(releerVistos);

  function reproducir(numero: number) {
    abrir({ tipo: 'reproducir', anime, numeros, numero, idioma });
  }

  /** Muestra el estado nuevo mientras se guarda; si falla, vuelve al anterior y avisa. */
  async function cambiarEstado(nuevo: number) {
    menu = null;
    if (nuevo === estado) return;
    const anterior = estado;
    estado = nuevo;
    guardando = true;
    avisoBiblioteca = '';
    try {
      await fijarEstado(serie, nuevo);
      avisarCambio(serie.aid);
    } catch (e) {
      console.error(e);
      estado = anterior;
      avisoBiblioteca = `No se pudo guardar el estado: ${textoDeError(e)}`;
    } finally {
      guardando = false;
    }
  }

  /** Menú abierto bajo la fila de acciones: el de la biblioteca o el de «más opciones». */
  let menu = $state<'estado' | 'mas' | null>(null);

  /** Pestañas del móvil: cada una sale cuando hay algo que enseñar. En el resto, las secciones van seguidas. */
  type Pestana = 'episodios' | 'relacionadas' | 'recomendadas';
  const pestanas = $derived<{ id: Pestana; nombre: string }[]>([
    ...(ficha ? [{ id: 'episodios' as const, nombre: 'Episodios' }] : []),
    ...(relacionadas.length > 0 ? [{ id: 'relacionadas' as const, nombre: 'Relacionadas' }] : []),
    ...(recomendadas.length > 0 ? [{ id: 'recomendadas' as const, nombre: 'Recomendadas' }] : []),
  ]);
  let elegida = $state<Pestana>('episodios');
  const pestana = $derived(pestanas.some((p) => p.id === elegida) ? elegida : pestanas[0]?.id);
  const seVe = (p: Pestana) => !pantalla.movil || pestana === p;
  let forzarEscoger = $state(false);
  let enlaceCopiado = $state(false);

  async function copiarEnlace() {
    try {
      await navigator.clipboard.writeText(`https://animeav1.com/media/${anime.slug}`);
      enlaceCopiado = true;
      setTimeout(() => (enlaceCopiado = false), 2000);
    } catch (e) {
      console.error(e);
    }
    menu = null;
  }

  function elegirOtraObra() {
    menu = null;
    preguntaDescartada = false;
    forzarEscoger = true;
  }

  async function alternar() {
    guardando = true;
    avisoBiblioteca = '';
    try {
      favorito = await alternarFavorito(serie);
    } catch (e) {
      console.error(e);
      avisoBiblioteca = `No se pudo cambiar el favorito: ${textoDeError(e)}`;
    } finally {
      guardando = false;
    }
  }
</script>

<main class="pantalla ficha zona-oscura">
  {#if fondo}
    <div class={['fondo', { panoramico: fondo === urlFondo }]} aria-hidden="true" {@attach imagenArriba}>
      <img
        class={{ listo: fondoListo, difuso: fondo !== media?.banner && fondo !== urlFondo }}
        src={fondo}
        alt=""
        onload={() => (fondoListo = true)}
        onerror={() => (fondosFallidos = [...fondosFallidos, fondo])}
      />
    </div>
  {/if}
  <div class="capa">
    <button class="volver" onclick={cerrarSuperior} aria-label="Volver" title="Volver">
      {#if pantalla.movil}<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 12H5M11 6l-6 6 6 6" /></svg>{:else}←{/if}
    </button>
    <div class="cabecera">
      {#if !pantalla.movil}
        <div class="portada-ficha"><Portada
            aid={anime.aid}
            titulo={ficha?.title || anime.title}
            preferida={media?.portada ? portadaGrande(media.portada) : null}
          /></div>
      {/if}
      <div class="datos">
        <div class="encabezado">
          {#if logo}
            <h1 class="titulo-logo">
              <img src={logo} alt={ficha?.title || anime.title} onerror={() => (logoFallido = true)} />
            </h1>
            <!-- El logo suele estar en el idioma original: el título en letras latinas dice qué serie es. -->
            <p class="subtitulo-logo" aria-hidden="true">{ficha?.title || anime.title}</p>
          {:else}
            <h1>{ficha?.title || anime.title}</h1>
          {/if}
          {#if pantalla.movil}
            <p class="linea">{chips.join(' · ')}&nbsp;</p>
          {:else if chips.length > 0}
            <ul class="chips" aria-label="Datos de la serie">
              {#each chips as c (c)}<li>{c}</li>{/each}
            </ul>
          {/if}
        </div>
        <div class="acciones">
          {#if principal}
            <button class="principal" onclick={() => reproducir(principal.numero)}>
              <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4.5v15l13-7.5z" /></svg>
              {textoPrincipal(principal)}
            </button>
          {/if}
          {#if bibliotecaOk}
            <button
              class={['icono', { 'con-nombre': pantalla.movil }]}
              onclick={alternar}
              disabled={guardando}
              aria-pressed={favorito}
              title={favorito ? 'Quitar de favoritos' : 'Marcar como favorito'}
              aria-label="Favorito"
            >
              <svg viewBox="0 0 24 24" aria-hidden="true" class={{ relleno: favorito }}>
                <path d="M12 20.5s-7.5-4.6-7.5-10.2A4.3 4.3 0 0 1 12 7.6a4.3 4.3 0 0 1 7.5 2.7c0 5.6-7.5 10.2-7.5 10.2z" />
              </svg>
              {#if pantalla.movil}Favorita{/if}
            </button>
            <div class="ancla">
              <button
                class={['icono', { activo: estado !== 0 && !pantalla.movil, 'con-nombre': pantalla.movil }]}
                onclick={() => (menu = menu === 'estado' ? null : 'estado')}
                disabled={guardando}
                aria-haspopup="menu"
                aria-expanded={menu === 'estado'}
                title={estado !== 0 ? `En tu biblioteca: ${nombreEstado(estado)}` : 'Guardar en tu biblioteca'}
                aria-label={estado !== 0 ? `En tu biblioteca: ${nombreEstado(estado)}. Cambiar` : 'Guardar en tu biblioteca'}
              >
                <svg viewBox="0 0 24 24" aria-hidden="true" class={{ relleno: estado !== 0 }}>
                  <path d="M6 3h12a1 1 0 0 1 1 1v17l-7-4-7 4V4a1 1 0 0 1 1-1z" />
                </svg>
                {#if pantalla.movil}{estado !== 0 ? nombreEstado(estado) : 'Guardar'}{/if}
              </button>
              <Menu abierto={menu === 'estado'} etiqueta="Estado en tu biblioteca" alCerrar={() => (menu = null)}>
                {#each [{ valor: 0, nombre: 'Sin estado' }, ...ESTADOS] as e (e.valor)}
                  <button role="menuitemradio" aria-checked={estado === e.valor} onclick={() => cambiarEstado(e.valor)}>
                    <svg class="marca-menu" viewBox="0 0 24 24" aria-hidden="true">
                      {#if estado === e.valor}<path d="M5 12.5l4.5 4.5L19 7.5" />{/if}
                    </svg>
                    {e.nombre}
                  </button>
                {/each}
              </Menu>
            </div>
          {/if}
          {#if pantalla.movil}
            <button class="icono con-nombre" onclick={copiarEnlace}>
              <svg viewBox="0 0 24 24" aria-hidden="true">
                {#if enlaceCopiado}<path d="M5 12.5l4.5 4.5L19 7.5" />{:else}<path d="M10 14a4 4 0 0 0 5.7 0l3-3A4 4 0 0 0 13 5.3l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3A4 4 0 0 0 11 18.7l1-1" />{/if}
              </svg>
              <span role="status">{enlaceCopiado ? 'Copiado' : 'Copiar enlace'}</span>
            </button>
            {#if opcionesObra.length > 1}
              <button class="icono con-nombre" aria-label="Elegir otra obra de AniList" onclick={elegirOtraObra}>
                <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 8h13M13 4l4 4-4 4M20 16H7M11 12l-4 4 4 4" /></svg>
                Otra obra
              </button>
            {/if}
          {:else}
            <div class="ancla">
              <button
                class="icono"
                onclick={() => (menu = menu === 'mas' ? null : 'mas')}
                aria-haspopup="menu"
                aria-expanded={menu === 'mas'}
                title="Más opciones"
                aria-label="Más opciones"
              >
                <svg viewBox="0 0 24 24" aria-hidden="true" class="puntos">
                  <circle cx="12" cy="5" r="1.6" /><circle cx="12" cy="12" r="1.6" /><circle cx="12" cy="19" r="1.6" />
                </svg>
              </button>
              <Menu abierto={menu === 'mas'} etiqueta="Más opciones" alCerrar={() => (menu = null)}>
                {#if opcionesObra.length > 1}
                  <button role="menuitem" onclick={elegirOtraObra}>Elegir otra obra de AniList</button>
                {/if}
                <button role="menuitem" onclick={copiarEnlace}>{enlaceCopiado ? 'Enlace copiado' : 'Copiar enlace de la serie'}</button>
              </Menu>
            </div>
          {/if}
        </div>
        {#if avisoBiblioteca}<p class="error" role="alert">{avisoBiblioteca}</p>{/if}
        {#if textoSinopsis}
          <div class="bloque-sinopsis">
            <p class={['sinopsis', { recortada: !sinopsisAbierta }]} bind:this={sinopsisEl}>{textoSinopsis}</p>
            {#if sinopsisRecorta || sinopsisAbierta}
              <button class="enlace" aria-expanded={sinopsisAbierta} onclick={() => (sinopsisAbierta = !sinopsisAbierta)}>
                {sinopsisAbierta ? 'Mostrar menos' : 'Mostrar más'}
              </button>
            {/if}
          </div>
        {/if}
        {#if pantalla.movil}
          {#if filas.length > 0}<p class="generos">{filas.flatMap((f) => f.valores).join(' · ')}</p>{/if}
        {:else if filas.length > 0}
          <dl class="filas">
            {#each filas as f (f.nombre)}
              <dt>{f.nombre}</dt>
              <dd>
                <ul class="chips etiquetas">
                  {#each filasAbiertas[f.nombre] ? f.valores : f.valores.slice(0, MAX_CHIPS_FILA) as v (v)}<li>{v}</li>{/each}
                  {#if f.valores.length > MAX_CHIPS_FILA}
                    <li class="mas">
                      <button class="enlace" onclick={() => (filasAbiertas[f.nombre] = !filasAbiertas[f.nombre])}>
                        {filasAbiertas[f.nombre] ? 'Mostrar menos' : `+${f.valores.length - MAX_CHIPS_FILA} más`}
                      </button>
                    </li>
                  {/if}
                </ul>
              </dd>
            {/each}
          </dl>
        {/if}
      </div>
    </div>

    {#if (dudoso || forzarEscoger) && !preguntaDescartada && opcionesObra.length > 0}
      <EscogerObra candidatos={opcionesObra} alElegir={elegir} alDescartar={() => {
          preguntaDescartada = true;
          forzarEscoger = false;
        }} />
    {/if}

    {#if cargando}<Esqueleto variante="fila" cantidad={6} />{/if}
    {#if error}
      <p class="error" role="alert">{error}</p>
      {#if !ficha}<button onclick={cargarEpisodios} disabled={cargando}>Reintentar</button>{/if}
    {/if}

    {#if pantalla.movil && pestanas.length > 0}
      <div class="pestanas" role="group" aria-label="Partes de la ficha">
        {#each pestanas as p (p.id)}
          <button aria-pressed={pestana === p.id} onclick={() => (elegida = p.id)}>{p.nombre}</button>
        {/each}
      </div>
    {/if}

    {#if ficha && seVe('episodios')}
      <EpisodiosFicha
        aid={anime.aid}
        titulo={serie.titulo}
        total={numeros.length}
        {mostrados}
        {vistos}
        {progresoPorNumero}
        principalNumero={principal?.numero}
        duracionMedia={media?.duracion}
        conCuenta={Boolean(sync.cuenta)}
        aviso={avisoEpisodios}
        difuminar={ajustes.difuminarMiniaturas}
        alReproducir={reproducir}
        alDesmarcar={desmarcar}
        alMarcarHasta={marcarHasta}
        descargaDe={(n) => descargas.get(n)}
        activa={colaDescargas.estado.activa}
        alDescargar={funciones.descargas ? descargarEpisodio : undefined}
      >
        {#snippet barra()}
          {#if funciones.descargas}
            <MenuDescargar {serie} {numeros} yaEstan={conFila} {idioma} duracionMin={media?.duracion} />
          {/if}
        {/snippet}
      </EpisodiosFicha>
    {/if}

    {#if relacionadas.length > 0 && seVe('relacionadas')}
      <ObrasFicha
        titulo="Relacionadas"
        obras={relacionadas}
        aviso={avisoObras?.seccion === 'relacionadas' ? avisoObras.texto : ''}
        alAbrir={(o) => abrirObra(o, 'relacionadas')}
      />
    {/if}
    {#if recomendadas.length > 0 && seVe('recomendadas')}
      <ObrasFicha
        titulo="Si te gustó esta…"
        obras={recomendadas}
        aviso={avisoObras?.seccion === 'recomendadas' ? avisoObras.texto : ''}
        alAbrir={(o) => abrirObra(o, 'recomendadas')}
      />
    {/if}
  </div>
</main>

<style>
  .ficha {
    position: relative;
    overflow: hidden;
    padding: 128px 48px 48px;
  }
  /* Banner o captura de fondo: se desplaza con la página y se funde con el fondo por dos velos. */
  .fondo {
    position: absolute;
    inset: 0 0 auto 0;
    /* Un banner de AniList mide unos 1900×550: con más alto que esto se ampliaría y se vería borroso. */
    height: min(85vh, max(420px, 36vw));
    overflow: hidden;
    z-index: 0;
    pointer-events: none;
  }
  /* El fondo de TMDB es 16:9 y de 1920 px: se puede mostrar a toda altura. */
  .fondo.panoramico {
    height: 85vh;
  }
  .fondo img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 20%;
    opacity: 0;
    filter: blur(16px);
    transition:
      opacity 700ms ease-out,
      filter 700ms ease-out;
  }
  /* Capturas y pósteres son pequeños (220–230 px): se difuminan, no se ven como imagen. */
  .fondo img.difuso.listo {
    transform: scale(1.1);
    filter: blur(18px) brightness(0.7) saturate(0.8);
  }
  .fondo img.listo {
    opacity: 0.4;
    /* Los banners de AniList son brillantes y saturados: se apagan para que no compitan con el texto. */
    filter: blur(0) brightness(0.7) saturate(0.8);
  }
  .fondo::before,
  .fondo::after {
    content: '';
    position: absolute;
    inset: 0;
  }
  .fondo::before {
    background: linear-gradient(to right, #0a0a0a 0%, rgb(10 10 10 / 0.88) 45%, rgb(10 10 10 / 0.45) 75%, transparent 100%);
  }
  .fondo::after {
    top: 50%;
    background: linear-gradient(to top, #0a0a0a 0%, rgb(10 10 10 / 0.85) 50%, transparent 100%);
  }
  .capa {
    position: relative;
    z-index: 1;
    display: grid;
    gap: 48px;
  }
  .volver {
    justify-self: start;
    width: 36px;
    padding: 0;
    font-size: 1.05rem;
    margin-bottom: -24px;
  }
  .cabecera {
    display: grid;
    grid-template-columns: clamp(200px, 22vw, 320px) 1fr;
    gap: 48px;
    align-items: start;
  }
  .portada-ficha {
    border: 1px solid var(--borde);
    border-radius: var(--radio-grande);
    overflow: hidden;
    box-shadow: 0 25px 50px -12px rgb(0 0 0 / 0.85);
  }
  .portada-ficha :global(.portada) {
    border-radius: 0;
  }
  .datos {
    display: flex;
    flex-direction: column;
    gap: 20px;
    min-width: 0;
  }
  .datos h1 {
    margin: 0;
    font-size: clamp(2.25rem, 1.4rem + 2.6vw, 3.75rem);
    line-height: 1;
    font-weight: 700;
    letter-spacing: -0.025em;
    text-wrap: balance;
  }
  /* El título bajo el logo se pega a él, no al resto de datos. */
  .subtitulo-logo {
    margin: -12px 0 0;
    color: var(--texto-suave);
    font-size: 1rem;
    text-shadow: 0 1px 3px rgb(0 0 0 / 0.85);
  }
  .titulo-logo img {
    display: block;
    max-width: min(100%, 560px);
    max-height: 180px;
    object-fit: contain;
    object-position: left;
    filter: drop-shadow(0 2px 8px rgb(0 0 0 / 0.6));
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .chips li {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 8px;
    border: 1px solid var(--borde);
    border-radius: 999px;
    font-size: 0.75rem;
    font-weight: 500;
    background: rgb(10 10 10 / 0.45);
    text-shadow: 0 1px 2px rgb(0 0 0 / 0.8);
  }
  .acciones {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
    /* Los botones de biblioteca llegan después de leer la base: se reserva la altura de la fila para que nada salte. */
    min-height: 36px;
  }
  .acciones .principal {
    padding: 8px 16px;
    box-shadow: 0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1);
    transition:
      transform 200ms ease-out,
      background 150ms;
  }
  .acciones .principal:hover:not(:disabled) {
    transform: scale(1.05);
  }
  .acciones .principal:active:not(:disabled) {
    transform: scale(0.95);
  }
  .icono {
    width: 36px;
    padding: 0;
    display: grid;
    place-items: center;
  }
  .icono svg {
    width: 18px;
    height: 18px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .icono svg.relleno {
    fill: currentColor;
  }
  /* Sobre el banner, el fondo translúcido de los controles se pierde: aquí llevan un fondo oscuro con desenfoque. */
  .acciones > .icono,
  .ancla > .icono,
  .volver {
    background: rgb(10 10 10 / 0.6);
    backdrop-filter: blur(8px);
    border-color: rgb(255 255 255 / 0.25);
  }
  .acciones > .icono:hover:not(:disabled),
  .ancla > .icono:hover:not(:disabled),
  .volver:hover {
    background: rgb(38 38 38 / 0.75);
  }
  .ancla {
    position: relative;
  }
  .ancla > .icono.activo,
  .ancla > .icono.activo:hover:not(:disabled) {
    background: var(--boton-claro);
    border-color: var(--boton-claro);
    color: var(--boton-claro-texto);
  }
  .icono svg.puntos {
    fill: currentColor;
    stroke: none;
  }
  /* El bloque del título solo cuenta como caja en el móvil. */
  .encabezado {
    display: contents;
  }
  :global([data-tactil]) .ficha {
    padding-top: calc(92px + var(--borde-arriba));
    padding-bottom: calc(48px + var(--borde-abajo));
  }
  :global([data-tactil]) .icono,
  :global([data-tactil]) .volver {
    width: 48px;
  }
  :global([data-tactil]) .acciones {
    min-height: 48px;
  }
  /* Móvil: la imagen arriba, con el título encima, y todo lo demás debajo en una columna. */
  :global([data-movil]) .ficha {
    --alto-imagen: max(260px, 35vh);
    padding: 0 var(--margen) calc(104px + var(--borde-abajo));
  }
  :global([data-movil]) .fondo,
  :global([data-movil]) .fondo.panoramico {
    height: var(--alto-imagen);
  }
  :global([data-movil]) .fondo img.listo:not(.difuso) {
    opacity: 1;
    filter: none;
  }
  :global([data-movil]) .fondo::before {
    background: linear-gradient(to bottom, rgb(10 10 10 / 0.6), transparent 30%);
  }
  :global([data-movil]) .fondo::after {
    top: 30%;
    background: linear-gradient(to top, #0a0a0a 1%, rgb(10 10 10 / 0.8) 35%, transparent);
  }
  :global([data-movil]) .capa,
  :global([data-movil]) .cabecera {
    grid-template-columns: minmax(0, 1fr);
    gap: 16px;
  }
  :global([data-movil]) .volver,
  :global([data-movil]) .volver:hover {
    position: absolute;
    top: calc(2px + var(--borde-arriba));
    left: calc(4px - var(--margen));
    z-index: 2;
    display: grid;
    place-items: center;
    margin: 0;
    border: 0;
    background: none;
    backdrop-filter: none;
    filter: drop-shadow(0 0 4px #000);
  }
  .volver svg {
    width: 24px;
    height: 24px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  :global([data-movil]) .datos {
    gap: 14px;
  }
  :global([data-movil]) .encabezado {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    gap: 8px;
    box-sizing: border-box;
    min-height: var(--alto-imagen);
    padding-top: calc(56px + var(--borde-arriba));
  }
  :global([data-movil]) .datos h1 {
    font-size: clamp(1.5rem, 6.7vw, 1.875rem);
    line-height: 1.12;
    text-shadow: 0 2px 10px rgb(0 0 0 / 0.7);
  }
  :global([data-movil]) .titulo-logo img {
    max-width: 75%;
    max-height: 84px;
  }
  :global([data-movil]) .subtitulo-logo {
    margin: 0;
    color: #e5e5e5;
  }
  .linea,
  .generos {
    margin: 0;
    color: #d8d8d8;
    font-size: 0.9375rem;
  }
  .generos {
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  /* «Continuar» a todo el ancho y, debajo, las acciones repartidas con su nombre. */
  :global([data-movil]) .acciones {
    display: flex;
    gap: 6px 0;
    margin: 0;
  }
  :global([data-movil]) .acciones .principal,
  :global([data-movil]) .acciones .principal:active:not(:disabled) {
    flex: 1 0 100%;
    justify-content: center;
    font-weight: 700;
    transform: none;
  }
  :global([data-movil]) .acciones > .icono,
  :global([data-movil]) .acciones > .ancla {
    /* Más de cero, para que no quepan junto a «Continuar»; con cuatro acciones siguen en una línea. */
    flex: 1 1 22%;
    min-width: 0;
  }
  /* El estado va el primero aunque en el escritorio vaya detrás de la favorita. */
  :global([data-movil]) .acciones > .ancla {
    order: 1;
  }
  :global([data-movil]) .acciones > .icono {
    order: 2;
  }
  .acciones .con-nombre,
  .acciones .con-nombre:hover:not(:disabled) {
    justify-items: center;
    align-content: center;
    gap: 5px;
    width: 100%;
    min-height: 60px;
    border: 0;
    background: none;
    backdrop-filter: none;
    font-size: 0.8125rem;
  }
  .acciones .con-nombre svg {
    width: 22px;
    height: 22px;
    stroke-linecap: round;
  }
  .pestanas {
    display: flex;
    gap: clamp(16px, 5vw, 22px);
    overflow-x: auto;
    margin-top: 4px;
    border-bottom: 2px solid var(--borde);
    scrollbar-width: none;
  }
  .pestanas button,
  .pestanas button:hover:not(:disabled) {
    flex: none;
    padding: 0 1px;
    border: 0;
    border-bottom: 3px solid transparent;
    border-radius: 0;
    background: none;
    color: var(--texto-suave);
  }
  .pestanas button[aria-pressed='true'] {
    border-bottom-color: var(--acento);
    color: var(--texto);
    font-weight: 700;
  }
  :global([data-movil]) .bloque-sinopsis {
    margin: 0;
  }
  :global([data-movil]) .sinopsis {
    font-size: 1rem;
    line-height: 1.5;
  }
  .bloque-sinopsis {
    max-width: 768px;
    margin-top: 8px;
  }
  .sinopsis {
    margin: 0;
    font-size: 1.125rem;
    line-height: 1.625;
    color: rgb(250 250 250 / 0.95);
    /* Sombra suave: ayuda a leer cuando el banner es claro detrás del texto. */
    text-shadow: 0 1px 3px rgb(0 0 0 / 0.85), 0 0 12px rgb(0 0 0 / 0.6);
  }
  .sinopsis.recortada {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .bloque-sinopsis .enlace {
    margin-top: 6px;
  }
  .filas {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 16px;
    align-items: start;
    max-width: 896px;
    margin: 0;
    padding-top: 24px;
    border-top: 1px solid var(--borde);
  }
  .filas dt {
    padding-top: 2px;
    color: var(--texto-suave);
    font-size: 0.75rem;
    font-weight: 600;
    letter-spacing: 0.05em;
    text-transform: uppercase;
  }
  .filas dd {
    margin: 0;
  }
  .etiquetas {
    gap: 6px;
  }
  .etiquetas li {
    padding: 2px 10px;
    border-color: var(--borde);
    background: var(--relleno);
  }
  .etiquetas li.mas {
    padding: 0 4px;
    border: 0;
    background: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .fondo img,
    .acciones .principal {
      transition: none;
    }
    .fondo img {
      filter: brightness(0.7) saturate(0.8);
    }
    .acciones .principal:hover:not(:disabled),
    .acciones .principal:active:not(:disabled) {
      transform: none;
    }
  }
</style>
