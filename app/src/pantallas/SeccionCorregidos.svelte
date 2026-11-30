<script lang="ts">
  import { onMount } from 'svelte';
  import { guardarAjuste, leerAjuste } from '../lib/datos.ts';
  import { textoDeError } from '../lib/errores.ts';
  import { sync } from '../lib/sync.svelte.ts';
  import { leerCorregidos, type VinculoCorregido } from '../lib/vinculosCorregidos.ts';

  // Vínculos con AniList que el repaso por malId corrigió. Solo se enseña si hay alguno.
  let lista = $state<VinculoCorregido[]>([]);
  let aviso = $state('');
  const fecha = (ms: number) => new Date(ms).toLocaleDateString('es', { day: 'numeric', month: 'short', year: 'numeric' });

  onMount(async () => {
    lista = leerCorregidos(await leerAjuste('vinculos_corregidos').catch(() => null));
  });

  async function borrar() {
    aviso = '';
    try {
      await guardarAjuste('vinculos_corregidos', '[]');
      lista = [];
    } catch (e) {
      aviso = `No se pudo borrar la lista: ${textoDeError(e)}`;
    }
  }
</script>

{#if lista.length > 0}
  <section class="corregidos" aria-labelledby="corregidos-titulo">
    <h3 class="grupo" id="corregidos-titulo">Vínculos corregidos</h3>
    <p class="explicacion">
      Estas series estaban unidas a otra obra de AniList. Mado las corrigió con el id de MyAnimeList que da la web de
      episodios.
      {#if sync.cuenta}Puede que Mado subiera progreso a las obras anteriores; revísalas en AniList.{/if}
    </p>
    <ul>
      {#each lista as c (c.aid)}
        <li>
          <strong>{c.titulo}</strong>
          <span class="suave">{c.antes.titulo} → {c.despues.titulo}</span>
          <span class="suave">{fecha(c.en)}</span>
        </li>
      {/each}
    </ul>
    <button onclick={borrar}>Borrar la lista</button>
    {#if aviso}<p class="error" role="alert">{aviso}</p>{/if}
  </section>
{/if}

<style>
  .corregidos {
    margin-top: 24px;
  }
  .corregidos ul {
    display: grid;
    gap: 10px;
    margin: 12px 0 16px;
    padding: 0;
    list-style: none;
  }
  .corregidos li {
    display: grid;
    gap: 2px;
  }
  .explicacion,
  .suave {
    color: var(--texto-suave);
    font-size: 0.875rem;
  }
  .explicacion {
    max-width: 60ch;
    margin: 0;
  }
</style>
