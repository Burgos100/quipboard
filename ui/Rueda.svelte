<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import Emoji from "./Emoji.svelte";
  import { ponerTema, temaGuardado } from "./temas.ts";
  import type { Color } from "./tipos";

  type Hueco = { id: string; nombre: string; emoji: string | null; color: Color };

  // Lo mismo que HUECOS en src-tauri/src/rueda.rs.
  const PUESTOS = 8;
  const FUERA = 222;
  const DENTRO = 84;

  let huecos: Hueco[] = $state([]);
  let elegido: number | null = $state(null);

  const cargar = () => invoke<Hueco[]>("huecos_rueda").then((h) => (huecos = h));

  cargar();
  listen("cambio", cargar);
  listen<number | null>("hueco", (e) => (elegido = e.payload));
  // El tema se cambia en la otra ventana.
  addEventListener("storage", () => ponerTema(temaGuardado()));

  function punto(radio: number, puesto: number) {
    const a = (puesto / PUESTOS) * 2 * Math.PI;
    return [Math.sin(a) * radio, -Math.cos(a) * radio];
  }

  function gajo(i: number) {
    const [a, b, c, d] = [punto(FUERA, i - 0.5), punto(FUERA, i + 0.5), punto(DENTRO, i + 0.5), punto(DENTRO, i - 0.5)];
    return `M${a}A${FUERA} ${FUERA} 0 0 1 ${b}L${c}A${DENTRO} ${DENTRO} 0 0 0 ${d}Z`;
  }
</script>

<main>
  <svg viewBox="-240 -240 480 480" aria-hidden="true">
    {#each { length: PUESTOS }, i}
      {const [x, y] = $derived(punto(8, i))}
      <path d={gajo(i)} class={{ libre: !huecos[i], elegido: huecos[i] && elegido === i }}
        style:transform={huecos[i] && elegido === i ? `translate(${x}px, ${y}px)` : undefined} />
    {/each}
    <circle r={DENTRO - 6} />
  </svg>
  {#each huecos as h, i (h.id)}
    {const [x, y] = $derived(punto(elegido === i ? 163 : 155, i))}
    <div class={["puesto", { elegido: elegido === i }]} style:left="{240 + x}px" style:top="{240 + y}px">
      <Emoji emoji={h.emoji} nombre={h.nombre} color={h.color} />
      <span>{h.nombre}</span>
    </div>
  {/each}
  <p>
    {#if !huecos.length}Marca favoritos con la estrella
    {:else if elegido !== null && huecos[elegido]}<strong>{huecos[elegido].nombre}</strong>
    {:else}Suelta para cancelar{/if}
  </p>
</main>

<style>
  main { position: relative; width: 480px; height: 480px; overflow: hidden; }

  path, circle { fill: var(--ficha); stroke: var(--contorno); stroke-width: 2; }

  circle { fill: var(--carcasa); }

  .libre { fill: var(--hueco); opacity: 0.75; }

  path.elegido { fill: var(--accion); stroke: var(--accion); }

  .puesto {
    position: absolute;
    display: grid;
    gap: 5px;
    justify-items: center;
    width: 92px;
    font-size: 1rem;
    font-weight: 600;
    line-height: 1.15;
    text-align: center;
    transform: translate(-50%, -50%);
  }

  .puesto.elegido { color: var(--sobre-accion); }

  .puesto :global(:is(img, .emoji, .inicial)) { scale: 1.25; }

  span, strong {
    display: -webkit-box;
    max-width: 100%;
    overflow: hidden;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  strong { font: 700 21px/1.05 var(--condensada); -webkit-line-clamp: 3; line-clamp: 3; }

  p {
    position: absolute;
    inset: 175px;
    display: grid;
    place-items: center;
    color: var(--apagado);
    text-align: center;
  }

  p strong { color: var(--texto); }
</style>
