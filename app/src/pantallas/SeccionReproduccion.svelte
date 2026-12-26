<script lang="ts">
  import FilaAjuste from '../lib/componentes/FilaAjuste.svelte';
  import { ajustes } from '../lib/ajustes.svelte.ts';
  import { LIMITES } from '../lib/ajustes.ts';
  import {
    cambiarAniskip,
    cambiarHwdec,
    cambiarIdiomaDefecto,
    cambiarRecordarServidor,
    cambiarRedimension,
    cambiarSaltoCorto,
    cambiarSaltoLargo,
    cambiarSiguienteAuto,
  } from '../lib/cambiosAjustes.ts';
  import { validarSalto } from '../lib/continuar.ts';
  import { funciones } from '../lib/sistema.ts';
  import { HWDECS, REDIMENSIONES } from '../lib/reproduccion.ts';
  import { SALTO_CORTO_S, SALTO_LARGO_S } from '../lib/saltos.ts';

  let corto = $state(String(ajustes.saltoCorto));
  let largo = $state(String(ajustes.saltoLargo));

  const cortoOk = $derived(validarSalto(corto, ...LIMITES.saltoCorto));
  const largoOk = $derived(validarSalto(largo, ...LIMITES.saltoLargo));

  // Se guarda al instante, pero solo cuando el valor es válido.
  function cambiarCorto() {
    if (cortoOk !== null) cambiarSaltoCorto(cortoOk);
  }

  function cambiarLargo() {
    if (largoOk !== null) cambiarSaltoLargo(largoOk);
  }

  // Al salir del campo con un valor inválido, vuelve el último guardado.
  function alSalirCorto() {
    if (cortoOk === null) corto = String(ajustes.saltoCorto);
  }

  function alSalirLargo() {
    if (largoOk === null) largo = String(ajustes.saltoLargo);
  }

  function restablecer() {
    corto = String(SALTO_CORTO_S);
    largo = String(SALTO_LARGO_S);
    cambiarSaltoCorto(SALTO_CORTO_S);
    cambiarSaltoLargo(SALTO_LARGO_S);
  }
</script>

<h2>Reproducción</h2>

<FilaAjuste id="salto-corto" titulo="Salto corto" ayuda="Segundos del salto normal. Entre {LIMITES.saltoCorto[0]} y {LIMITES.saltoCorto[1]}.">
  <input
    id="salto-corto"
    class="numero"
    bind:value={corto}
    oninput={cambiarCorto}
    onblur={alSalirCorto}
    inputmode="numeric"
    aria-invalid={cortoOk === null}
    aria-describedby="salto-corto-ayuda"
  />
  <span class="unidad">s</span>
</FilaAjuste>

<FilaAjuste id="salto-largo" titulo="Salto largo" ayuda="Segundos del salto grande. Entre {LIMITES.saltoLargo[0]} y {LIMITES.saltoLargo[1]}.">
  <input
    id="salto-largo"
    class="numero"
    bind:value={largo}
    oninput={cambiarLargo}
    onblur={alSalirLargo}
    inputmode="numeric"
    aria-invalid={largoOk === null}
    aria-describedby="salto-largo-ayuda"
  />
  <span class="unidad">s</span>
</FilaAjuste>

<div class="pie">
  <button onclick={restablecer}>Restablecer saltos ({SALTO_CORTO_S} y {SALTO_LARGO_S} s)</button>
</div>

<FilaAjuste
  id="idioma-defecto"
  titulo="Idioma por defecto"
  ayuda="Solo para las series en las que todavía no elegiste uno; lo que elegiste por serie manda."
>
  <select id="idioma-defecto" value={ajustes.idiomaDefecto} onchange={(e) => cambiarIdiomaDefecto(e.currentTarget.value === 'DUB' ? 'DUB' : 'SUB')}>
    <option value="SUB">SUB</option>
    <option value="DUB">DUB</option>
  </select>
</FilaAjuste>

<FilaAjuste id="siguiente-auto" titulo="Pasar al siguiente episodio solo" ayuda="Al acabar, salta al siguiente tras la cuenta atrás. Desactivado, solo con el botón.">
  <input id="siguiente-auto" type="checkbox" checked={ajustes.siguienteAuto} onchange={(e) => cambiarSiguienteAuto(e.currentTarget.checked)} />
</FilaAjuste>

<FilaAjuste
  id="aniskip"
  titulo="Botón «Saltar intro» (AniSkip)"
  ayuda="Pide a AniSkip el tramo del opening. Envía a ese servicio el id de la serie, el episodio, la duración del vídeo y tu IP. Desactivado, no se consulta nada."
>
  <input id="aniskip" type="checkbox" checked={ajustes.aniskipActivo} onchange={(e) => cambiarAniskip(e.currentTarget.checked)} />
</FilaAjuste>

<FilaAjuste id="redimension" titulo="Tamaño del vídeo" ayuda="Cómo encaja el vídeo cuando la ventana no tiene su misma proporción.">
  <select id="redimension" value={String(ajustes.redimension)} onchange={(e) => cambiarRedimension(Number(e.currentTarget.value))}>
    {#each REDIMENSIONES as r, i (r.nombre)}<option value={String(i)}>{r.nombre}</option>{/each}
  </select>
</FilaAjuste>

<FilaAjuste
  id="recordar-servidor"
  titulo="Recordar el último servidor"
  ayuda="Prueba primero el servidor del último episodio que viste. Si falla, sigue con los demás como siempre."
>
  <input id="recordar-servidor" type="checkbox" checked={ajustes.recordarServidor} onchange={(e) => cambiarRecordarServidor(e.currentTarget.checked)} />
</FilaAjuste>

{#if funciones.hwdec}
  <FilaAjuste id="hwdec" titulo="Decodificación por hardware" ayuda="Usa la tarjeta gráfica para el vídeo. Si ves cortes o colores raros, prueba el modo compatible o usa el procesador. Vale desde el siguiente episodio.">
    <select id="hwdec" value={String(ajustes.hwdec)} onchange={(e) => cambiarHwdec(Number(e.currentTarget.value))}>
      {#each HWDECS as h, i (h.valor)}<option value={String(i)}>{h.nombre}</option>{/each}
    </select>
  </FilaAjuste>
{/if}

<style>
  .numero {
    width: 72px;
    text-align: right;
    color: var(--texto);
  }
  .unidad {
    color: var(--texto-suave);
  }
  input[aria-invalid='true'] {
    outline: 2px solid #e53935;
  }
  .pie {
    display: flex;
    justify-content: flex-end;
    padding: 12px 0 16px;
    border-bottom: 1px solid var(--borde);
  }
</style>
