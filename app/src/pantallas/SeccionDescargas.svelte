<script lang="ts">
  import { onMount } from 'svelte';
  import FilaAjuste from '../lib/componentes/FilaAjuste.svelte';
  import { abrirCarpetaDescargas, carpetaDescargas, elegirCarpetaDescargas, type CarpetaDescargas } from '../lib/descargas.ts';
  import { textoTamano } from '../lib/descargasVista.ts';
  import { textoDeError } from '../lib/errores.ts';

  // Solo la carpeta: la ventana nunca escribe la ruta; la elige Rust con el diálogo del sistema y la guarda él.
  let carpeta = $state<CarpetaDescargas | null>(null);
  let ocupado = $state(false);
  let mensaje = $state('');

  /** OneDrive sube a la nube lo que hay en su carpeta: cientos de MB por episodio. */
  const enOneDrive = $derived(/[\\/]OneDrive( - [^\\/]+)?([\\/]|$)/i.test(carpeta?.ruta ?? ''));
  const ayuda = $derived.by(() => {
    if (!carpeta) return 'Cargando…';
    const libre = carpeta.libre === null ? 'espacio libre desconocido' : `${textoTamano(carpeta.libre)} libres`;
    return enOneDrive ? `${carpeta.ruta} · ${libre}. Está dentro de OneDrive: los vídeos se subirán a la nube.` : `${carpeta.ruta} · ${libre}`;
  });

  onMount(async () => {
    try {
      carpeta = await carpetaDescargas();
    } catch (e) {
      console.error(e);
      mensaje = textoDeError(e);
    }
  });

  async function cambiar() {
    ocupado = true;
    mensaje = '';
    try {
      const nueva = await elegirCarpetaDescargas();
      if (nueva) carpeta = nueva;
    } catch (e) {
      console.error(e);
      mensaje = textoDeError(e);
    } finally {
      ocupado = false;
    }
  }

  async function abrirCarpeta() {
    mensaje = '';
    try {
      await abrirCarpetaDescargas(null);
    } catch (e) {
      console.error(e);
      mensaje = textoDeError(e);
    }
  }
</script>

<h2>Descargas</h2>

<FilaAjuste id="descargas-carpeta" titulo="Carpeta" {ayuda}>
  <button id="descargas-carpeta" aria-label="Abrir la carpeta de descargas" onclick={abrirCarpeta} disabled={!carpeta}>Abrir</button>
  <button onclick={cambiar} disabled={ocupado}>Cambiar…</button>
</FilaAjuste>
{#if mensaje}<p class="error" role="alert">{mensaje}</p>{/if}
