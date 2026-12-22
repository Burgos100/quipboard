<script lang="ts">
  /** De 0 a 1, ya en escala de decibelios. */
  const { nivel }: { nivel: number } = $props();
</script>

<div
  role="meter"
  aria-label="Nivel de tu micrófono"
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={Math.round(nivel * 100)}
  title="Nivel de tu micrófono"
>
  <span class={{ alto: nivel > 0.97 }} style:transform="scaleX({nivel})"></span>
</div>

<style>
  div {
    flex: 0 0 110px;
    height: 10px;
    overflow: hidden;
    background: var(--hueco);
    border: 1px solid var(--contorno);
    border-radius: 5px;
  }

  span {
    display: block;
    height: 100%;
    background: var(--texto);
    transform-origin: left;
  }

  /* Tan alto que la voz se distorsiona. */
  .alto { background: var(--pico); }
</style>
