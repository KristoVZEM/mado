<script lang="ts">
  import { getVersion } from '@tauri-apps/api/app';
  import { onMount, tick, untrack } from 'svelte';
  import FilaTactil from '../lib/componentes/FilaTactil.svelte';
  import OpcionTactil from '../lib/componentes/OpcionTactil.svelte';
  import { actualizacion, buscarActualizacion } from '../lib/actualizacion.svelte.ts';
  import { LIMITES, opcionesDeSalto } from '../lib/ajustes.ts';
  import { ajustes } from '../lib/ajustes.svelte.ts';
  import { textoDeVersion } from '../lib/ajustesCategorias.ts';
  import { ACENTOS, PARTES_INICIO, TAMANOS_POSTER, TEMAS, parteOculta, resumenPartes } from '../lib/apariencia.ts';
  import { alAtras, irAtras } from '../lib/atras.svelte.ts';
  import {
    cambiarAcento,
    cambiarActualizarAlAbrir,
    cambiarAniskip,
    cambiarDifuminado,
    cambiarEspera,
    cambiarIdiomaDefecto,
    cambiarOrden,
    cambiarRecordarServidor,
    cambiarRedimension,
    cambiarSaltoCorto,
    cambiarSaltoLargo,
    cambiarSiguienteAuto,
    cambiarTamanoPosters,
    cambiarTema,
    mostrarParte,
  } from '../lib/cambiosAjustes.ts';
  import { AUTO_RESPALDOS, ESPERAS_CONEXION, nombreRespaldo } from '../lib/datosAjustes.ts';
  import { nav } from '../lib/navegacion.svelte.ts';
  import { aLaVista, pantalla } from '../lib/pantalla.svelte.ts';
  import { REDIMENSIONES } from '../lib/reproduccion.ts';
  import { cargarCuenta, sync } from '../lib/sync.svelte.ts';
  import { TareasDatos } from '../lib/tareasDatos.svelte.ts';
  import { hayClaveTmdb } from '../lib/tmdbCliente.ts';
  import SeccionAnilist from './SeccionAnilist.svelte';
  import SeccionImportar from './SeccionImportar.svelte';
  import SeccionTmdb from './SeccionTmdb.svelte';

  // Ajustes en Android, en el móvil y en la tablet: una página con lo que más se cambia, y lo demás un nivel más adentro.
  const TITULOS = {
    principal: 'Ajustes',
    anilist: 'AniList',
    tmdb: 'TMDB',
    copias: 'Copias e importar',
    ukiku: 'Importar de Ukiku',
    mas: 'Más ajustes',
    partes: 'Partes de Inicio',
  } as const;
  type Pagina = keyof typeof TITULOS;

  const ICONOS = {
    cuenta: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 20.5c0-3.6 3.6-5.5 8-5.5s8 1.9 8 5.5',
    imagen: 'M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM3 16l5-5 5 5 3-3 5 5',
    idioma: 'M4 4h16a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1h-9l-5 4v-4H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z',
    siguiente: 'M6 5v14l10-7zM19 5v14',
    intro: 'M4 6v12l8-6zM12 6v12l8-6z',
    tema: 'M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z',
    color: 'M12 3s6.5 6.6 6.5 11a6.5 6.5 0 0 1-13 0C5.5 9.6 12 3 12 3z',
    copias: 'M3 4h18v4H3zM5 8v12h14V8M10 12h4',
    version: 'M12 4v11M7 10.5l5 5 5-5M5 20h14',
    mas: 'M3 7h9M18 7h3M3 17h3M12 17h9M15 9.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM9 19.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z',
  };

  const IDIOMAS = [{ valor: 'SUB', nombre: 'SUB' }, { valor: 'DUB', nombre: 'DUB' }] as const;
  const ORDENES = [{ valor: 0, nombre: 'Del primero al último' }, { valor: 1, nombre: 'Del último al primero' }];
  /** Las opciones que se guardan por su posición en la lista. */
  const porPosicion = (lista: readonly { nombre: string; color?: string }[]) =>
    lista.map((o, i) => ({ valor: i, nombre: o.nombre, color: o.color }));
  const enSegundos = (valores: number[]) => valores.map((v) => ({ valor: v, nombre: `${v} s` }));

  const tareas = new TareasDatos();
  let version = $state('');
  let hayClave = $state(false);

  /** Las páginas abiertas encima de la principal, con lo que se había bajado en la que se dejó. */
  let ruta = $state.raw<{ pagina: Pagina; bajado: number }[]>([]);
  const pagina = $derived<Pagina>(ruta.at(-1)?.pagina ?? 'principal');

  onMount(() => {
    void tareas.cargar();
    void cargarCuenta();
    getVersion()
      .then((v) => (version = textoDeVersion(v, __COMMIT__)))
      .catch((e) => console.error('versión de la app:', e));
  });

  // La clave se pone y se quita en su página: al volver se mira otra vez.
  $effect(() => {
    if (pagina !== 'principal') return;
    hayClaveTmdb().then((hay) => (hayClave = hay), (e) => console.error(e instanceof Error ? e.message : e));
  });

  $effect(() => {
    if (ruta.length > 0) return alAtras(volver);
  });

  // La vuelta de AniList enseña su página, se estuviera donde se estuviera.
  $effect(() => {
    if (!nav.cuentasPedidas) return;
    nav.cuentasPedidas = false;
    untrack(() => {
      ruta = [];
      ir('anilist');
    });
  });

  function ir(a: Pagina) {
    ruta = [...ruta, { pagina: a, bajado: window.scrollY }];
    dejarPagina(0);
  }

  function volver() {
    const { bajado } = ruta.at(-1)!;
    ruta = ruta.slice(0, -1);
    dejarPagina(bajado);
  }

  function dejarPagina(bajado: number) {
    tareas.avisar('');
    if (tareas.porRestaurar !== null && !tareas.ocupado) tareas.noRestaurar();
    void tick().then(() => window.scrollTo(0, bajado));
  }

  const conVolver = $derived(pantalla.movil || ruta.length > 0);
  const textoVersion = $derived(
    actualizacion.estado === 'comprobando'
      ? 'Buscando…'
      : [version && `Versión ${version}`, actualizacion.mensaje].filter(Boolean).join('. '),
  );
</script>

<!-- En una tablet, Ajustes está en la barra de secciones: solo hace falta volver desde las páginas de dentro. -->
<div class={['cabecera', { 'con-volver': conVolver }]}>
  {#if conVolver}
    <button class="volver" aria-label="Volver" onclick={irAtras}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 12H5M11 6l-6 6 6 6" /></svg></button>
  {/if}
  <h1>{TITULOS[pagina]}</h1>
</div>

{#if pagina === 'principal'}
  <h2>Cuentas</h2>
  <FilaTactil titulo="AniList" valor={sync.cuenta ? `Conectada como ${sync.cuenta.nombre}` : 'Sin conectar'} icono={ICONOS.cuenta} abre alPulsar={() => ir('anilist')} />
  <FilaTactil titulo="TMDB" valor={hayClave ? 'Conectado' : 'Sin clave. Añade logos y fondos de más calidad'} icono={ICONOS.imagen} abre alPulsar={() => ir('tmdb')} />

  <h2>Reproducción</h2>
  <OpcionTactil
    titulo="Idioma por defecto"
    nota="Solo para las series en las que todavía no elegiste uno."
    icono={ICONOS.idioma}
    opciones={IDIOMAS}
    elegida={ajustes.idiomaDefecto}
    alElegir={cambiarIdiomaDefecto}
  />
  <FilaTactil titulo="Siguiente episodio automático" icono={ICONOS.siguiente} activo={ajustes.siguienteAuto} alCambiar={cambiarSiguienteAuto} />
  <FilaTactil
    titulo="Botón «Saltar intro»"
    valor="Envía a AniSkip la serie, el episodio, su duración y tu IP"
    icono={ICONOS.intro}
    activo={ajustes.aniskipActivo}
    alCambiar={cambiarAniskip}
  />

  <h2>Apariencia</h2>
  <OpcionTactil titulo="Tema" icono={ICONOS.tema} opciones={TEMAS.map((t) => ({ valor: t.id, nombre: t.nombre }))} elegida={ajustes.tema} alElegir={cambiarTema} />
  <OpcionTactil titulo="Color de acento" icono={ICONOS.color} opciones={porPosicion(ACENTOS)} elegida={ajustes.acento} alElegir={cambiarAcento} />

  <h2>Datos</h2>
  <FilaTactil titulo="Copias e importar" valor="Exportar, restaurar y traer lo de Ukiku" icono={ICONOS.copias} abre alPulsar={() => ir('copias')} />

  <h2>Acerca de</h2>
  <FilaTactil
    titulo="Buscar actualizaciones"
    valor={textoVersion}
    icono={ICONOS.version}
    deshabilitada={actualizacion.estado === 'comprobando' || actualizacion.estado === 'descargando'}
    alPulsar={() => void buscarActualizacion(true)}
  />
  <FilaTactil titulo="Más ajustes" icono={ICONOS.mas} abre alPulsar={() => ir('mas')} />
{:else if pagina === 'mas'}
  <h2>Reproductor</h2>
  <OpcionTactil titulo="Salto corto" opciones={enSegundos(opcionesDeSalto(ajustes.saltoCorto, ...LIMITES.saltoCorto))} elegida={ajustes.saltoCorto} alElegir={cambiarSaltoCorto} />
  <OpcionTactil titulo="Salto largo" opciones={enSegundos(opcionesDeSalto(ajustes.saltoLargo, ...LIMITES.saltoLargo))} elegida={ajustes.saltoLargo} alElegir={cambiarSaltoLargo} />
  <OpcionTactil titulo="Tamaño del vídeo" opciones={porPosicion(REDIMENSIONES)} elegida={ajustes.redimension} alElegir={cambiarRedimension} />
  <FilaTactil titulo="Recordar el último servidor" activo={ajustes.recordarServidor} alCambiar={cambiarRecordarServidor} />

  <h2>Listas e Inicio</h2>
  <OpcionTactil titulo="Tamaño de los pósters" opciones={porPosicion(TAMANOS_POSTER)} elegida={ajustes.tamanoPosters} alElegir={cambiarTamanoPosters} />
  <OpcionTactil titulo="Orden de los episodios" opciones={ORDENES} elegida={ajustes.ordenDescendente ? 1 : 0} alElegir={(v) => cambiarOrden(v === 1)} />
  <FilaTactil titulo="Difuminar episodios sin ver" activo={ajustes.difuminarMiniaturas} alCambiar={cambiarDifuminado} />
  <FilaTactil titulo="Partes de Inicio" valor={resumenPartes(ajustes.inicioOcultas)} abre alPulsar={() => ir('partes')} />

  <h2>Red y mantenimiento</h2>
  <OpcionTactil
    titulo="Espera de conexión"
    nota="Lo que se espera a la fuente antes de darla por caída. Con una conexión lenta, sube el tiempo."
    opciones={porPosicion(ESPERAS_CONEXION)}
    elegida={ajustes.espera}
    alElegir={cambiarEspera}
  />
  <FilaTactil titulo="Buscar actualizaciones al abrir" activo={ajustes.actualizarAlAbrir} alCambiar={cambiarActualizarAlAbrir} />
  <FilaTactil titulo="Limpiar imágenes de TMDB" valor="Se vuelven a pedir al abrir cada serie" deshabilitada={tareas.ocupado} alPulsar={() => void tareas.limpiarTmdb()} />
  <FilaTactil titulo="Guardar registro de errores" valor="No lleva tokens ni claves" deshabilitada={tareas.ocupado} alPulsar={() => void tareas.guardarRegistro()} />
{:else if pagina === 'partes'}
  <p class="intro">Elige qué se ve en Inicio.</p>
  {#each PARTES_INICIO as p (p.id)}
    <FilaTactil titulo={p.nombre} activo={!parteOculta(ajustes.inicioOcultas, p.id)} alCambiar={(visible) => mostrarParte(p.id, visible)} />
  {/each}
{:else if pagina === 'copias'}
  {const bloqueada = $derived(tareas.ocupado || tareas.porRestaurar !== null)}
  <p class="intro">Si desinstalas Mado, se borran tus datos y las copias automáticas. Exporta una copia para no perderlos.</p>
  <FilaTactil titulo="Exportar una copia" valor="Guarda tus datos en un archivo" deshabilitada={tareas.ocupado} alPulsar={() => void tareas.exportar()} />
  <OpcionTactil
    titulo="Copia automática"
    nota="Se hace al abrir la app y se conservan las 5 últimas."
    opciones={porPosicion(AUTO_RESPALDOS)}
    elegida={tareas.autoRespaldo}
    alElegir={(v) => tareas.cambiarAutoRespaldo(v)}
  />
  <FilaTactil titulo="Restaurar una copia" valor="Sustituye todos tus datos" deshabilitada={bloqueada} alPulsar={() => void tareas.elegirParaRestaurar()} />
  {#if tareas.respaldos.length > 0}
    <OpcionTactil
      titulo="Copias guardadas en la app"
      nota="Elige la que quieras restaurar."
      valor="Las automáticas y la de antes de restaurar"
      opciones={tareas.respaldos.map((r) => ({ valor: r, nombre: nombreRespaldo(r) }))}
      deshabilitada={bloqueada}
      alElegir={(r) => (tareas.porRestaurar = { ruta: r, nombre: nombreRespaldo(r) })}
    />
  {/if}
  {#if tareas.porRestaurar !== null}
    <div class="confirmar" role="alertdialog" aria-label="Confirmar la restauración" {@attach aLaVista}>
      <p>
        Vas a sustituir <strong>todos tus datos actuales</strong> (historial, favoritos, progreso, ajustes) por los de la copia
        <code>{tareas.porRestaurar.nombre}</code>. Los de ahora se guardan antes: quedarán en «Copias guardadas en la app».
      </p>
      <div class="acciones">
        <button class="principal" onclick={() => tareas.restaurar()} disabled={tareas.ocupado}>Sí, restaurar</button>
        <button onclick={() => tareas.noRestaurar()} disabled={tareas.ocupado}>Cancelar</button>
      </div>
    </div>
  {/if}
  <FilaTactil titulo="Importar de Ukiku" abre alPulsar={() => ir('ukiku')} />
{:else}
  <!-- `formulario` es para los párrafos y botones sueltos; las cuentas ya vienen en filas. -->
  <div class={['seccion', { formulario: pagina === 'ukiku' }]}>
    {#if pagina === 'anilist'}<SeccionAnilist />{:else if pagina === 'tmdb'}<SeccionTmdb />{:else}<SeccionImportar />{/if}
  </div>
{/if}

{#if tareas.mensaje}
  <p class={['mensaje', { error: tareas.falloMensaje }]} role={tareas.falloMensaje ? 'alert' : 'status'} {@attach aLaVista}>{tareas.mensaje}</p>
{/if}

<style>
  .cabecera {
    display: flex;
    align-items: center;
    min-height: 48px;
    margin: -8px 0 8px;
  }
  .con-volver {
    margin-left: -14px;
  }
  .cabecera h1 {
    margin: 0;
  }
  .volver {
    display: grid;
    place-items: center;
    width: 48px;
    padding: 0;
    border: 0;
    background: none;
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
  h2 {
    margin: 24px 0 10px;
    font-size: 1.05rem;
  }
  .cabecera + h2 {
    margin-top: 8px;
  }
  .intro {
    margin: 0 0 16px;
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  /* El título de la sección ya es el de la página. */
  .seccion > :global(h3) {
    display: none;
  }
  .acciones {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .mensaje {
    margin: 12px 0 0;
    overflow-wrap: anywhere;
  }
</style>
