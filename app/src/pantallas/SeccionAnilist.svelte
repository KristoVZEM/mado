<script lang="ts">
  import { onMount } from 'svelte';
  import FilaAjuste from '../lib/componentes/FilaAjuste.svelte';
  import { guardarAjuste, leerAjuste } from '../lib/datos.ts';
  import { textoImportacion, textoNoAnadidas, textoPorBuscar } from '../lib/importacionTexto.ts';
  import { buscarEnCatalogo } from '../lib/navegacion.svelte.ts';
  import {
    autorizar,
    cancelarVistaPrevia,
    cargarCuenta,
    cargarNoAnadidas,
    CLIENT_ID_TOKEN,
    conectar,
    confirmarVistaPrevia,
    desconectar,
    sincronizarAhora,
    sync,
    urlDeAutorizacion,
  } from '../lib/sync.svelte.ts';
  import { sistema } from '../lib/sistema.ts';

  let clientId = $state('');
  let token = $state('');
  let copiado = $state(false);
  let conToken = $state(false);

  const clientIdOk = $derived(/^[1-9]\d{0,9}$/.test(clientId.trim()) && Number(clientId) <= 2_000_000_000);
  const ocupado = $derived(sync.fase === 'trabajando');

  let verNoAnadidas = $state(false);
  const importando = $derived(sync.importacion?.fin === null);
  const textoTraer = $derived(sync.importacion ? textoImportacion(sync.importacion) : null);

  onMount(async () => {
    await cargarCuenta();
    void cargarNoAnadidas();
    clientId = (await leerAjuste('anilist_client_id').catch(() => null)) ?? CLIENT_ID_TOKEN;
  });

  async function copiarEnlace() {
    if (!clientIdOk) return;
    await guardarAjuste('anilist_client_id', clientId.trim()).catch(console.error);
    try {
      await navigator.clipboard.writeText(urlDeAutorizacion(Number(clientId)));
      copiado = true;
    } catch {
      copiado = false;
    }
  }

  async function pulsarAutorizar() {
    if (!(await autorizar())) conToken = true;
  }

  async function pulsarConectar() {
    const t = token;
    token = ''; // el token no se queda en el campo
    await conectar(t);
  }

  const fecha = (ms: number) => new Date(ms).toLocaleString('es');
</script>

<h3 class="grupo">AniList</h3>

{#if sync.cuenta}
  <FilaAjuste
    id="anilist-sync"
    titulo="Conectada como {sync.cuenta.nombre}"
    ayuda={sync.cuenta.ultimaSync !== null ? `Última sincronización: ${fecha(sync.cuenta.ultimaSync)}.` : 'Aún no sincronizaste.'}
  >
    {#if sync.fase !== 'vista-previa'}
      <button id="anilist-sync" onclick={sincronizarAhora} disabled={ocupado}>Sincronizar ahora</button>
      <button onclick={desconectar} disabled={ocupado}>Desconectar</button>
    {/if}
  </FilaAjuste>
  {#if sync.fase === 'vista-previa' && sync.plan}
    <div class="confirmar" role="group" aria-label="Vista previa de la primera sincronización">
      <p>Esto es lo que va a pasar. Lo que se suba a AniList no se puede deshacer.</p>
      <ul>
        <li>Se subirán <strong>{sync.plan.subir.length}</strong> series a AniList.</li>
        <li>Se bajarán <strong>{sync.plan.bajar.length}</strong> cambios a esta app.</li>
        {#if sync.porBuscar}<li>{textoPorBuscar(sync.porBuscar)}</li>{/if}
        <li>
          Estados distintos en ambos lados: <strong>{sync.plan.conflictos}</strong> (gana el cambio más reciente; si no
          hay fecha local, gana AniList).
        </li>
      </ul>
      <div class="acciones-confirmar">
        <button class="principal" onclick={confirmarVistaPrevia} disabled={ocupado}>Sincronizar</button>
        <button onclick={cancelarVistaPrevia} disabled={ocupado}>Cancelar</button>
      </div>
    </div>
  {/if}
  {#if textoTraer}
    <p class="traer" role={importando ? undefined : 'status'}>{textoTraer}</p>
  {/if}
  {#if sync.noAnadidas.length > 0}
    <div class="no-anadidas">
      <span>{textoNoAnadidas(sync.noAnadidas.length)}</span>
      <button aria-expanded={verNoAnadidas} aria-controls="anilist-no-anadidas" onclick={() => (verNoAnadidas = !verNoAnadidas)}>
        {verNoAnadidas ? 'Ocultar' : 'Ver cuáles'}
      </button>
    </div>
    <div id="anilist-no-anadidas" hidden={!verNoAnadidas}>
      {#if verNoAnadidas}
        <p class="pista">Pulsa una para buscarla en el Catálogo y añadirla a mano.</p>
        <ul class="titulos">
          {#each sync.noAnadidas as n (n.anilistId)}
            <li><button class="enlace" onclick={() => buscarEnCatalogo(n.titulo)}>{n.titulo}</button></li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
{:else}
  <FilaAjuste id="anilist-estado" titulo="Cuenta sin conectar" ayuda="Conecta tu cuenta para sincronizar tu lista con la de AniList.">
    <button class="principal" onclick={pulsarAutorizar} disabled={ocupado}>Conectar con AniList</button>
  </FilaAjuste>
  <details class="reserva" bind:open={conToken}>
    <summary>¿No vuelve a Mado? Conectar con un token</summary>
    <ol>
      <li>Copia el enlace, ábrelo en tu navegador y autoriza. AniList te mostrará un token.</li>
      <li>Pega el token y pulsa Conectar. Se guarda en {sistema.llavero}.</li>
    </ol>
    <FilaAjuste id="anilist-client" titulo="Client ID" ayuda="Ya está puesto el de Mado. Cámbialo solo si quieres usar tu propia app de AniList.">
      <input id="anilist-client" class="campo" bind:value={clientId} inputmode="numeric" aria-invalid={clientId !== '' && !clientIdOk} />
    </FilaAjuste>
    <FilaAjuste id="anilist-enlace" titulo="Enlace de autorización" ayuda="Ábrelo en el navegador y autoriza la app.">
      {#if copiado}<span role="status" class="copiado">Enlace copiado.</span>{/if}
      <button id="anilist-enlace" onclick={copiarEnlace} disabled={!clientIdOk}>Copiar enlace</button>
    </FilaAjuste>
    <FilaAjuste id="anilist-token" titulo="Token" ayuda="El que te muestra AniList tras autorizar.">
      <input id="anilist-token" class="campo" bind:value={token} type="password" autocomplete="off" spellcheck="false" />
      <button class="principal" onclick={pulsarConectar} disabled={ocupado || token.trim() === ''}>Conectar</button>
    </FilaAjuste>
  </details>
{/if}

{#if sync.mensaje}
  <p class={['mensaje', { error: sync.fase === 'error' }]} role={sync.fase === 'error' ? 'alert' : 'status'}>{sync.mensaje}</p>
{/if}

<style>
  .campo {
    width: 200px;
  }
  .copiado {
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  .reserva {
    margin-top: 12px;
  }
  .reserva summary {
    color: var(--texto-suave);
    font-size: 0.875rem;
    cursor: pointer;
  }
  .reserva ol {
    max-width: 60ch;
    margin: 8px 0;
    color: var(--texto-suave);
    font-size: 0.875rem;
    padding-left: 20px;
  }
  .confirmar ul {
    margin: 0 0 12px;
    padding-left: 20px;
  }
  .acciones-confirmar {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .traer {
    margin: 12px 0 0;
    font-variant-numeric: tabular-nums;
  }
  .no-anadidas {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-top: 12px;
  }
  .pista {
    margin: 12px 0 0;
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  .titulos {
    display: grid;
    gap: 12px;
    margin: 12px 0 0;
    padding: 0;
    list-style: none;
  }
  .titulos .enlace {
    text-align: left;
    font-size: 0.9rem;
    overflow-wrap: anywhere;
  }
  /* En una lista las zonas de toque van una tras otra: con el margen negativo de `.enlace` se pisarían. */
  :global(:root[data-tactil]) .titulos {
    gap: 0;
  }
  :global(:root[data-tactil]) .titulos .enlace {
    margin-block: 0;
    padding-block: 8px;
  }
  .mensaje {
    margin: 12px 0 0;
  }
</style>
