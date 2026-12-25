<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, untrack } from "svelte";
  import { SIN_EFECTOS, segundos, type Sonido } from "./tipos";

  interface Props {
    sonido: Sonido;
    alElegir: (recorte: [number, number] | null) => void;
    alCerrar: () => void;
  }
  const { sonido, alElegir, alCerrar }: Props = $props();

  // Como RECORTE_MINIMO_MS en src-tauri/src/biblioteca.rs.
  const MINIMO = 100;
  const COLUMNAS = 200;
  const PASO = 10;

  const total = untrack(() => sonido.duracion_ms);
  let desde = $state(untrack(() => sonido.recorte?.[0] ?? 0));
  let hasta = $state(untrack(() => sonido.recorte?.[1] ?? total));
  let onda: number[] = $state([]);
  let error = $state("");
  /** Cambia en cada escucha; cero es silencio. */
  let turno = $state(0);
  let ultimo = 0;
  let reloj: ReturnType<typeof setTimeout> | undefined;
  let dialogo: HTMLDialogElement;

  const entero = $derived(desde === 0 && hasta === total);
  const parte = (ms: number) => `${(ms / total) * 100}%`;

  $effect(() => dialogo.showModal());
  onDestroy(callar);

  $effect(() => {
    invoke<number[]>("onda_de", { id: sonido.id, columnas: COLUMNAS })
      .then((o) => (onda = o))
      .catch((e) => (error = String(e)));
  });

  function callar() {
    clearTimeout(reloj);
    if (!turno) return;
    turno = 0;
    invoke("dejar_de_oir").catch(() => {});
  }

  async function escuchar() {
    error = "";
    const [a, b] = [desde, hasta];
    const mio = ++ultimo;
    try {
      await invoke("oir_cambio", { id: sonido.id, recorte: [a, b], efectos: SIN_EFECTOS });
      if (mio !== ultimo) return;
      turno = mio;
      reloj = setTimeout(() => (turno = 0), b - a);
    } catch (e) {
      error = String(e);
    }
  }

  /** El tirador que se mueve se detiene antes de pasar al otro. */
  function mover(cual: "desde" | "hasta", e: Event & { currentTarget: HTMLInputElement }) {
    callar();
    const v = e.currentTarget.valueAsNumber;
    if (cual === "desde") desde = Math.max(0, Math.min(v, hasta - MINIMO));
    // El último paso rara vez cae justo en el final.
    else hasta = v > total - PASO ? total : Math.max(v, desde + MINIMO);
    e.currentTarget.valueAsNumber = cual === "desde" ? desde : hasta;
  }
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-recorte">
  <div class="contenido">
    <h2 id="titulo-recorte">Recortar «{sonido.nombre}»</h2>
    <div class="onda">
      <svg viewBox="0 0 {COLUMNAS} 100" preserveAspectRatio="none" aria-hidden="true">
        {#each onda as pico, i (i)}
          {const alto = $derived(Math.max(1.5, (pico / 255) * 92))}
          {const ms = $derived(((i + 0.5) / COLUMNAS) * total)}
          <rect x={i + 0.15} y={50 - alto / 2} width="0.7" height={alto} class={{ dentro: ms >= desde && ms <= hasta }} />
        {/each}
      </svg>
      {#if turno}
        {#key turno}
          <div class="tramo" style:left="calc(14px + (100% - 28px) * {desde / total})"
            style:width="calc((100% - 28px) * {(hasta - desde) / total})">
            <span style:animation-duration="{hasta - desde}ms"></span>
          </div>
        {/key}
      {/if}
      <input class="inicio" type="range" min="0" max={total} step={PASO} value={desde}
        oninput={(e) => mover("desde", e)} aria-label="Inicio" aria-valuetext={segundos(desde)} />
      <input class="fin" type="range" min="0" max={total} step={PASO} value={hasta}
        oninput={(e) => mover("hasta", e)} aria-label="Fin" aria-valuetext={segundos(hasta)} />
    </div>
    <div class="tiempos">
      <span>De <strong>{segundos(desde)}</strong> a <strong>{segundos(hasta)}</strong></span>
      <span class="nota">Suena {segundos(hasta - desde)}</span>
    </div>
    <p class="nota">Arrastra los bordes, o ajústalos con las flechas del teclado. El audio original se conserva entero.</p>
    {#if error}<p role="alert">{error}</p>{/if}
    <div class="acciones">
      <button type="button" class="plano" onclick={turno ? callar : escuchar} disabled={!onda.length}>
        {turno ? "Parar" : "Escuchar"}
      </button>
      <button type="button" class="plano aparte" disabled={entero} onclick={() => {
        callar();
        [desde, hasta] = [0, total];
      }}>Usar todo</button>
      <button type="button" class="plano" onclick={() => dialogo.close()}>Cancelar</button>
      <button type="button" class="fuerte" onclick={() => {
        alElegir(entero ? null : [desde, hasta]);
        dialogo.close();
      }}>Recortar</button>
    </div>
  </div>
</dialog>

<style>
  dialog { width: min(720px, calc(100vw - 32px)); }

  .onda { position: relative; height: 140px; background: var(--hueco); border-radius: var(--radio); }

  /* 14 px a cada lado: el ancho de un tirador. */
  svg { position: absolute; left: 14px; width: calc(100% - 28px); height: 100%; }

  rect { fill: var(--contorno); opacity: 0.45; }

  .dentro { fill: var(--accion); opacity: 1; }

  /* Dos controles encima del otro: solo se agarran sus tiradores. */
  .onda input {
    position: absolute;
    top: 0;
    width: calc(100% - 14px);
    height: 100%;
    pointer-events: none;
  }

  .onda .inicio { left: 0; }

  .onda .fin { left: 14px; }

  .onda input:focus-visible { outline: none; }

  .onda input::-webkit-slider-runnable-track { height: 100%; background: none; border: 0; }

  .onda input::-webkit-slider-thumb {
    width: 14px;
    height: 140px;
    margin: 0;
    background: linear-gradient(90deg, #0000 40%, var(--sobre-accion) 40% 60%, #0000 60%) center / 100% 28px no-repeat var(--accion);
    border-radius: 0;
    cursor: ew-resize;
    pointer-events: auto;
  }

  .onda .inicio::-webkit-slider-thumb { border-radius: var(--radio) 0 0 var(--radio); }

  .onda .fin::-webkit-slider-thumb { border-radius: 0 var(--radio) var(--radio) 0; }

  .onda input:focus-visible::-webkit-slider-thumb { outline: 3px solid var(--texto); outline-offset: 1px; }

  .tramo { position: absolute; inset-block: 0; overflow: hidden; pointer-events: none; }

  .tramo span {
    position: absolute;
    inset: 0;
    border-left: 2px solid var(--luz);
    animation: avanzar linear both;
  }

  .tiempos { display: flex; gap: 14px; justify-content: space-between; font-size: 17px; font-variant-numeric: tabular-nums; }

  @keyframes avanzar {
    to { transform: translateX(100%); }
  }
</style>
