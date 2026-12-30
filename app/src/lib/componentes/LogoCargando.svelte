<script lang="ts">
  /** El logo de Mado con los ojos vivos, mientras se prepara un episodio. El dibujo es el de `docs/logo/mado.svg`. */
  const OJOS = [
    { x: 69, y: 69, giro: -8, escala: 0.95 },
    { x: 187, y: 70, giro: 9, escala: 0.8 },
    { x: 128, y: 128, giro: -3, escala: 1.2 },
    { x: 68, y: 187, giro: 6, escala: 0.8 },
    { x: 187, y: 186, giro: -7, escala: 0.95 },
  ];
</script>

<div class="cargando" role="status" aria-label="Cargando el episodio">
  <svg viewBox="0 0 256 256" aria-hidden="true">
    <rect width="256" height="256" rx="58" fill="#ffe107" />
    <rect x="40" y="40" width="176" height="176" rx="8" fill="#f5eedc" />
    <path d="M98 40V216M157 40V216M40 98H216M40 157H216" stroke="#161616" stroke-width="5" />
    {#each OJOS as o, i (i)}
      <g transform="translate({o.x} {o.y}) rotate({o.giro}) scale({o.escala})">
        <g class="ojo" style:animation-delay="{i * 0.16}s">
          <path d="M-20 0Q0-17 20 0Q0 17-20 0Z" fill="#161616" />
          <g class="iris">
            <circle r="9" fill="#e8412a" />
            <ellipse rx="2.3" ry="7" fill="#161616" />
            <circle cx="-3.4" cy="-3.6" r="1.7" fill="#fff" />
          </g>
        </g>
      </g>
    {/each}
    <rect x="40" y="40" width="176" height="176" rx="8" fill="none" stroke="#161616" stroke-width="10" />
  </svg>
</div>

<style>
  .cargando {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    background: #000;
  }
  svg {
    width: clamp(88px, 13vw, 132px);
    max-height: 60%;
    animation: respirar 2.4s ease-in-out infinite;
  }
  .ojo {
    animation: parpadear 2.4s infinite;
  }
  .iris {
    animation: mirar 2.4s ease-in-out infinite;
  }
  @keyframes respirar {
    50% {
      transform: scale(1.05);
    }
  }
  @keyframes parpadear {
    0%,
    38%,
    50%,
    100% {
      transform: scaleY(1);
    }
    44% {
      transform: scaleY(0.08);
    }
  }
  @keyframes mirar {
    0%,
    100% {
      transform: translateX(-5px);
    }
    55%,
    80% {
      transform: translateX(5px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    svg,
    .ojo,
    .iris {
      animation: none;
    }
  }
</style>
