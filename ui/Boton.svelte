<script lang="ts">
  import { nombreAtajo } from "./atajos.ts";
  import type { Sonido } from "./tipos";

  interface Props {
    sonido: Sonido;
    /** Cambia cada vez que empieza a sonar; `ms` en cero es silencio. */
    suena: { turno: number; ms: number } | undefined;
    /** Otro programa tiene tomado su atajo. */
    ocupado: boolean;
    alPulsar: () => void;
    alEditar: () => void;
  }
  const { sonido, suena, ocupado, alPulsar, alEditar }: Props = $props();

  const sonando = $derived(!!suena?.ms);
  const duracion = $derived.by(() => {
    const s = sonido.duracion_ms / 1000;
    if (s < 60) return `${s.toLocaleString("es", { maximumFractionDigits: 1 })} s`;
    return `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  });
</script>

<div class="lugar" id="s-{sonido.id}" data-color={sonido.color}>
  <button
    class={["goma", { sonando, perdido: sonido.perdido }]}
    onclick={alPulsar}
    oncontextmenu={alEditar}
  >
    <span class="nombre">{sonido.nombre}</span>
    <span class="dato">
      {sonido.perdido ? "Falta el archivo" : sonando ? "Sonando" : duracion}
      {#if sonido.atajo}
        <kbd title={ocupado ? `Otro programa está usando ${nombreAtajo(sonido.atajo)}` : undefined}>
          {ocupado ? "Atajo ocupado" : nombreAtajo(sonido.atajo)}
        </kbd>
      {/if}
    </span>
    {#if suena?.ms}
      {#key suena.turno}
        <span class="avance" style:animation-duration="{suena.ms}ms"></span>
      {/key}
    {/if}
  </button>
  <button class="editar" onclick={alEditar} aria-label="Editar {sonido.nombre}">Editar</button>
</div>

<style>
  .lugar {
    position: relative;
    height: 124px;
    padding-bottom: 9px;
  }

  .goma {
    --pared: color-mix(in srgb, var(--goma) 52%, #000);
    position: relative;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    width: 100%;
    height: 100%;
    padding: 12px 14px 16px;
    overflow: hidden;
    color: var(--rotulo);
    text-align: left;
    background: var(--goma);
    border: 0;
    border-radius: 12px;
    box-shadow:
      inset 0 2px 0 #ffffff40,
      0 9px 0 var(--pared);
    transition:
      transform 70ms ease-out,
      box-shadow 70ms ease-out;
  }

  .goma:active {
    transform: translateY(8px);
    box-shadow:
      inset 0 2px 0 #ffffff26,
      0 1px 0 var(--pared);
  }

  /* Encendido por dentro, medio hundido, como un pad retroiluminado. */
  .sonando:not(:active) {
    transform: translateY(5px);
    box-shadow:
      inset 0 0 0 4px var(--luz),
      0 4px 0 var(--pared),
      0 0 22px 2px #ffd02e66;
  }

  .perdido {
    background: repeating-linear-gradient(-45deg, #57504a 0 10px, #4b453f 10px 20px);
    color: var(--texto);
    --pared: #2b2723;
  }

  .nombre {
    display: -webkit-box;
    overflow: hidden;
    padding-bottom: 4px;
    font: 800 25px/1.08 var(--condensada);
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .dato {
    display: flex;
    gap: 8px;
    justify-content: space-between;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  kbd { overflow: hidden; font: inherit; text-overflow: ellipsis; }

  .avance {
    position: absolute;
    inset: auto 0 0;
    height: 12px;
    background: var(--luz);
    border-top: 2px solid var(--tinta);
    transform-origin: left;
    animation: avanzar linear both;
  }

  @keyframes avanzar {
    from { transform: scaleX(0); }
  }

  .editar {
    position: absolute;
    right: 8px;
    bottom: 24px;
    padding: 3px 9px;
    font-weight: 600;
    color: var(--texto);
    background: var(--tinta);
    border: 0;
    border-radius: 5px;
    opacity: 0;
  }

  .lugar:hover .editar, .editar:focus-visible, .goma:focus-visible + .editar { opacity: 1; }

  @media (prefers-reduced-motion: reduce) {
    .goma { transition: none; }
  }
</style>
