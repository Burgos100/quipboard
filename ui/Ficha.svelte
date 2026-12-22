<script lang="ts">
  import type { Snippet } from "svelte";
  import Emoji from "./Emoji.svelte";
  import type { Color } from "./tipos";

  interface Props {
    nombre: string;
    emoji: string | null;
    color?: Color;
    /** Cambia cada vez que empieza a sonar; `ms` en cero es silencio. */
    suena?: { turno: number; ms: number };
    /** Elegida para agregar. Sin definir, es un botón común. */
    elegida?: boolean;
    apagada?: boolean;
    dato?: string;
    alPulsar: () => void;
    alMenu?: () => void;
    alMirar: () => void;
    /** Botones que aparecen al pasar por encima. */
    acciones: Snippet;
  }
  const { nombre, emoji, color, suena, elegida, apagada, dato, alPulsar, alMenu, alMirar, acciones }: Props = $props();
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class={["ficha", { sonando: suena?.ms, elegida, apagada }]} onpointerenter={alMirar} onfocusin={alMirar}>
  <button class="tocar" onclick={alPulsar} oncontextmenu={alMenu} aria-pressed={elegida} title={nombre}>
    <Emoji {emoji} {nombre} {color} />
    <span class="nombre">{nombre}</span>
    {#if dato}<span class="dato">{dato}</span>{/if}
  </button>
  <div class="acciones-ficha">{@render acciones()}</div>
  {#if suena?.ms}
    {#key suena.turno}
      <span class="avance" style:animation-duration="{suena.ms}ms"></span>
    {/key}
  {/if}
</div>

<style>
  .ficha {
    position: relative;
    min-width: 0;
    overflow: hidden;
    background: var(--ficha);
    border-radius: var(--radio-ficha);
    box-shadow: var(--sombra-ficha);
  }

  .ficha:hover, .ficha:focus-within { background: var(--ficha-viva); }

  .tocar {
    display: flex;
    gap: 9px;
    align-items: center;
    width: 100%;
    height: 44px;
    padding: 0 10px;
    text-align: left;
    background: none;
    border: 0;
    border-radius: var(--radio-ficha);
  }

  .tocar:active { background: var(--velo); }

  .tocar:focus-visible { outline-offset: -3px; }

  .nombre { flex: 1; overflow: hidden; font-weight: 600; text-overflow: ellipsis; white-space: nowrap; }

  .dato {
    max-width: 45%;
    padding: 1px 6px;
    overflow: hidden;
    font-size: 12px;
    color: var(--apagado);
    text-overflow: ellipsis;
    white-space: nowrap;
    background: var(--hueco);
    border-radius: 4px;
  }

  .acciones-ficha {
    position: absolute;
    inset: 0 4px 0 auto;
    display: flex;
    align-items: center;
    padding-left: 18px;
    background: linear-gradient(90deg, transparent, var(--ficha-viva) 16px);
    opacity: 0;
    pointer-events: none;
  }

  .ficha:hover .acciones-ficha, .acciones-ficha:focus-within, .tocar:focus-visible + .acciones-ficha {
    opacity: 1;
    pointer-events: auto;
  }

  .acciones-ficha :global(button) {
    display: grid;
    place-items: center;
    width: 30px;
    height: 32px;
    padding: 0;
    color: var(--apagado);
    background: none;
    border: 0;
    border-radius: 6px;
  }

  .acciones-ficha :global(button:hover), .acciones-ficha :global(button[aria-pressed="true"]) { color: var(--texto); }

  .sonando { box-shadow: inset 0 0 0 2px var(--luz), var(--halo); }

  .elegida { --texto: #fff; --apagado: #fff; color: #fff; background: var(--elegida); }

  .elegida:hover, .elegida:focus-within { --ficha-viva: var(--elegida-viva); }

  .apagada .tocar { cursor: default; }

  .apagada .nombre, .apagada :global(img), .apagada :global(.emoji) { opacity: 0.5; }

  .avance {
    position: absolute;
    inset: auto 0 0;
    height: 4px;
    background: var(--luz);
    transform-origin: left;
    animation: avanzar linear both;
  }

  @keyframes avanzar {
    from { transform: scaleX(0); }
  }
</style>
