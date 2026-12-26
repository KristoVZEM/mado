<script lang="ts" module>
  /** Una obra de AniList como tarjeta: póster, título y, si la hay, una etiqueta (p. ej. «Secuela»). */
  export interface ObraTarjeta {
    anilistId: number;
    titulo: string;
    portada: string | null;
    etiqueta?: string;
  }
</script>

<script lang="ts">
  // Obras de AniList en la Ficha (relacionadas, recomendadas), con el póster de AniList.
  let {
    titulo,
    obras,
    aviso = '',
    alAbrir,
  }: { titulo: string; obras: ObraTarjeta[]; aviso?: string; alAbrir: (o: ObraTarjeta) => void } = $props();
</script>

<section class="relacionadas" aria-label={titulo}>
  <h2>{titulo}</h2>
  <!-- Siempre presente: una región viva que nace ya con texto no suele anunciarse. -->
  <p class="aviso-obras" role="status">{aviso}</p>
  <ul class="tarjetas-rel">
    {#each obras as r (r.anilistId)}
      <li>
        <button class="rel" onclick={() => alAbrir(r)}>
          <span class="rel-marco">
            <span class="rel-inicial" aria-hidden="true">{r.titulo.trim().charAt(0).toUpperCase()}</span>
            {#if r.portada}
              <img src={r.portada} alt="" loading="lazy" onerror={(ev) => ((ev.currentTarget as HTMLImageElement).style.display = 'none')} />
            {/if}
            <span class="rel-contorno"></span>
          </span>
          <strong>{r.titulo}</strong>
          {#if r.etiqueta}<span class="rel-tipo">{r.etiqueta}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
</section>

<style>
  :global(.capa) h2 {
    margin: 0;
    font-size: 1.875rem;
    line-height: 1.2;
    font-weight: 700;
    letter-spacing: normal;
  }
  .aviso-obras {
    margin: 8px 0 0;
    color: var(--texto-suave);
  }
  .aviso-obras:empty {
    margin: 0;
  }
  .tarjetas-rel {
    display: flex;
    flex-wrap: wrap;
    gap: 20px 16px;
    margin: 12px 0 0;
    padding: 0;
    list-style: none;
  }
  .rel {
    display: grid;
    gap: 6px;
    width: 150px;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    align-content: start;
  }
  .rel:hover:not(:disabled) {
    background: none;
  }
  :global([data-movil]) .relacionadas h2 {
    display: none;
  }
  :global([data-movil]) .tarjetas-rel {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 18px 10px;
    margin: 0;
  }
  :global([data-movil]) .aviso-obras:not(:empty) {
    margin: 0 0 12px;
  }
  :global([data-movil]) .rel {
    width: 100%;
  }
  .rel-marco {
    position: relative;
    display: grid;
    place-items: center;
    aspect-ratio: 2 / 3;
    overflow: hidden;
    border-radius: var(--radio);
    background: var(--superficie-2);
  }
  .rel-marco img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    transition: opacity 300ms ease-out, transform 300ms ease-out;
  }
  .rel:hover .rel-marco img,
  .rel:focus-visible .rel-marco img {
    opacity: 0.8;
    transform: scale(1.05);
  }
  .rel-inicial {
    color: var(--texto-suave);
    font-size: 2rem;
  }
  .rel-contorno {
    position: absolute;
    inset: 0;
    border: 1px solid var(--borde);
    border-radius: var(--radio);
    pointer-events: none;
  }
  .rel strong {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    font-size: 0.875rem;
    font-weight: 500;
  }
  .rel-tipo {
    color: var(--texto-suave);
    font-size: 0.8rem;
  }
  @media (prefers-reduced-motion: reduce) {
    .rel-marco img {
      transition: none;
    }
    .rel:hover .rel-marco img,
    .rel:focus-visible .rel-marco img {
      transform: none;
    }
  }
</style>
