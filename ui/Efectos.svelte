<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, untrack } from "svelte";
  import { SIN_EFECTOS, conEfectos, segundos, suenaMs, type Efectos, type Sonido } from "./tipos";

  interface Props {
    sonido: Sonido;
    alElegir: (efectos: Efectos) => void;
    alCerrar: () => void;
  }
  const { sonido, alElegir, alCerrar }: Props = $props();

  let e = $state(untrack(() => ({ ...sonido.efectos })));
  let error = $state("");
  let suena = $state(false);
  let reloj: ReturnType<typeof setTimeout> | undefined;
  let dialogo: HTMLDialogElement;

  const numero = (n: number) => n.toLocaleString("es", { maximumFractionDigits: 2 });

  $effect(() => dialogo.showModal());
  onDestroy(callar);

  function callar() {
    clearTimeout(reloj);
    if (suena) invoke("dejar_de_oir").catch(() => {});
    suena = false;
  }

  async function escuchar() {
    error = "";
    const ms = suenaMs({ ...sonido, efectos: e });
    try {
      await invoke("oir_cambio", { id: sonido.id, recorte: sonido.recorte, efectos: e });
      clearTimeout(reloj);
      suena = true;
      reloj = setTimeout(() => (suena = false), ms);
    } catch (x) {
      error = String(x);
    }
  }
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-efectos">
  <div class="contenido">
    <h2 id="titulo-efectos">Efectos de «{sonido.nombre}»</h2>
    <label class="campo">
      <span>Tono: {e.tono === 0 ? "normal" : e.tono > 0 ? `más agudo (+${e.tono})` : `más grave (−${-e.tono})`}</span>
      <input type="range" min="-12" max="12" step="1" bind:value={e.tono} oninput={callar} />
    </label>
    <label class="campo">
      <span>Velocidad: {e.velocidad === 1 ? "normal" : `×${numero(e.velocidad)}`}</span>
      <input type="range" min="0.5" max="2" step="0.05" bind:value={e.velocidad} oninput={callar} />
    </label>
    <label><input type="checkbox" bind:checked={e.eco} onchange={callar} />Eco</label>
    <label><input type="checkbox" bind:checked={e.saturar} onchange={callar} />Saturado, como un micrófono reventado</label>
    <p class="nota">Dura {segundos(suenaMs({ ...sonido, efectos: e }))}. El audio original no cambia.</p>
    {#if error}<p role="alert">{error}</p>{/if}
    <div class="acciones">
      <button type="button" class="plano" onclick={suena ? callar : escuchar}>{suena ? "Parar" : "Escuchar"}</button>
      <button type="button" class="plano aparte" disabled={!conEfectos(e)} onclick={() => {
        callar();
        e = { ...SIN_EFECTOS };
      }}>Quitar todos</button>
      <button type="button" class="plano" onclick={() => dialogo.close()}>Cancelar</button>
      <button type="button" class="fuerte" onclick={() => {
        alElegir($state.snapshot(e));
        dialogo.close();
      }}>Aplicar</button>
    </div>
  </div>
</dialog>
