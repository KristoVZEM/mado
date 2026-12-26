<script lang="ts">
  import { avisoDeVersion } from '../actualizacion.ts';
  import { actualizacion, aplazarActualizacion, instalarActualizacion } from '../actualizacion.svelte.ts';
  import { agruparListas, bloquesDeNotas } from '../notasActualizacion.ts';
  import { funciones } from '../sistema.ts';

  // Las novedades van plegadas: el aviso es discreto y quien quiera las abre con «Novedades».
  let verNotas = $state(false);
  const elementos = $derived(actualizacion.notas ? agruparListas(bloquesDeNotas(actualizacion.notas)) : []);
</script>

<!-- Aviso de versión nueva: tarjeta de la pila de avisos del armazón (estilo `.tarjeta-aviso` en app.css). El armazón
     no está en el Reproductor: nunca aparece durante un episodio. -->
{#if actualizacion.estado === 'disponible' && !actualizacion.descartado}
  <div class="tarjeta-aviso" role="status">
    <div class="cuerpo"><strong>{avisoDeVersion(actualizacion.version)}</strong></div>
    {#if verNotas && elementos.length > 0}
      <!-- Texto plano: las notas vienen de un archivo remoto sin firmar y nunca se pintan como marcado. Sin `aria-live`
           propio para que abrirlas no las lea en voz alta de golpe. -->
      <div class="novedades ancho" id="novedades-version" aria-live="off">
        {#each elementos as e, i (i)}
          {#if e.tipo === 'titulo'}
            <h3>{e.texto}</h3>
          {:else if e.tipo === 'parrafo'}
            <p>{#each e.partes as p, j (j)}{#if p.negrita}<strong>{p.texto}</strong>{:else}{p.texto}{/if}{/each}</p>
          {:else}
            <ul>
              {#each e.items as item, k (k)}
                <li>{#each item as p, j (j)}{#if p.negrita}<strong>{p.texto}</strong>{:else}{p.texto}{/if}{/each}</li>
              {/each}
            </ul>
          {/if}
        {/each}
      </div>
    {/if}
    <div class="acciones">
      {#if elementos.length > 0}
        <button aria-expanded={verNotas} aria-controls="novedades-version" onclick={() => (verNotas = !verNotas)}>Novedades</button>
      {/if}
      <button onclick={aplazarActualizacion}>Más tarde</button>
      <button class="principal" onclick={() => instalarActualizacion()}>Actualizar</button>
    </div>
  </div>
{:else if actualizacion.estado === 'descargando'}
  <div class="tarjeta-aviso" role="status">
    <div class="cuerpo">
      <strong>Descargando la actualización</strong>
      {#if actualizacion.porcentaje !== null}<span class="detalle">{actualizacion.porcentaje} %</span>{/if}
    </div>
    {#if actualizacion.porcentaje !== null}
      <progress class="ancho" value={actualizacion.porcentaje} max="100" aria-hidden="true"></progress>
    {/if}
  </div>
{:else if actualizacion.estado === 'descargada' && !actualizacion.descartado}
  <div class="tarjeta-aviso" role="status">
    <div class="cuerpo">
      <strong>Actualización descargada</strong>
      <span class="detalle">
        {funciones.instalaElSistema ? 'Android te pedirá permiso y cerrará Mado. Después, vuelve a abrirlo.' : 'Lista para instalar.'}
      </span>
    </div>
    <div class="acciones">
      {#if funciones.instalaElSistema}<button onclick={aplazarActualizacion}>Más tarde</button>{/if}
      <button class="principal" onclick={() => instalarActualizacion()}>{funciones.instalaElSistema ? 'Instalar' : 'Instalar y reiniciar'}</button>
    </div>
  </div>
{:else if actualizacion.estado === 'fallo' && !actualizacion.descartado}
  <div class="tarjeta-aviso" role="alert">
    <div class="cuerpo">
      <strong>No se pudo actualizar</strong>
      <span class="detalle">{actualizacion.mensaje}</span>
    </div>
    <div class="acciones">
      <button onclick={aplazarActualizacion}>Cerrar</button>
      <button class="principal" onclick={() => instalarActualizacion()}>Reintentar</button>
    </div>
  </div>
{/if}

<style>
  /* Las novedades, con tope de alto para que la tarjeta no crezca hasta salirse de la ventana. */
  .novedades {
    max-height: 240px;
    overflow-y: auto;
    padding: 10px 2px 2px;
    border-top: 1px solid var(--borde);
    font-size: 0.875rem;
  }
  .novedades h3 {
    margin: 10px 0 4px;
    font-size: 0.875rem;
    font-weight: 700;
  }
  .novedades h3:first-child {
    margin-top: 0;
  }
  .novedades p {
    margin: 0 0 6px;
  }
  .novedades ul {
    margin: 0 0 6px;
    padding-left: 20px;
  }
  .novedades li {
    margin: 2px 0;
  }
  progress {
    width: 100%;
    height: 4px;
  }
</style>
