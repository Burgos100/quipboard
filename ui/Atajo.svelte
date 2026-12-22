<script lang="ts" module>
  import { invoke } from "@tauri-apps/api/core";

  // En fila: soltar y recuperar los atajos en desorden los dejaría sin funcionar.
  let cola: Promise<unknown> = Promise.resolve();
  const grabar = (activo: boolean) =>
    (cola = cola.then(() => invoke("grabar_atajo", { activo })).catch(() => {}));
</script>

<script lang="ts">
  import { leerTecla, nombreAtajo } from "./atajos.ts";

  interface Props {
    etiqueta: string;
    /** De quién es: el id de un sonido, `cortar`, `guardar` o `rueda`. */
    clave: string;
    atajo: string | null;
    ocupado: boolean;
    alCambiar: (atajo: string | null) => void;
  }
  const { etiqueta, clave, atajo, ocupado, alCambiar }: Props = $props();

  const id = $props.id();
  let grabando = $state(false);
  let error = $state("");

  $effect(() => {
    if (!grabando) return;
    grabar(true);
    return () => grabar(false);
  });

  function empezar() {
    error = "";
    grabando = true;
  }

  async function tecla(e: KeyboardEvent) {
    if (!grabando || e.key === "Tab") return;
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (e.key === "Escape") {
      grabando = false;
      return;
    }
    const leida = leerTecla(e);
    if (!leida) return;
    if ("error" in leida) {
      error = leida.error;
      return;
    }
    try {
      await cola;
      await invoke("probar_atajo", { atajo: leida.atajo, clave });
      error = "";
      grabando = false;
      alCambiar(leida.atajo);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="campo">
  <span id="{id}-e">{etiqueta}</span>
  <div class="fila">
    <button
      type="button"
      class={["tecla", { grabando }]}
      aria-labelledby="{id}-e {id}-v"
      aria-describedby="{id}-m"
      onclick={empezar}
      onkeydown={tecla}
      onblur={() => (grabando = false)}
    >
      <span id="{id}-v">{grabando ? "Pulsa las teclas…" : atajo ? nombreAtajo(atajo) : "Sin atajo"}</span>
    </button>
    {#if atajo && !grabando}
      <button type="button" class="plano" aria-label="Quitar atajo de {etiqueta}" onclick={() => {
        error = "";
        alCambiar(null);
      }}>Quitar</button>
    {/if}
  </div>
  <p id="{id}-m" class="nota" role="status">
    {error || (ocupado ? "Otro programa está usando este atajo. Elige otro." : "")}
  </p>
</div>

<style>
  .fila { display: flex; gap: 6px; }

  .tecla {
    flex: 1;
    min-width: 0;
    padding: 8px 10px;
    text-align: left;
    background: var(--hueco);
    border: 1px solid var(--contorno);
    border-radius: var(--radio);
  }

  .tecla:hover, .grabando { border-color: var(--texto); }

  .nota:empty { display: none; }
</style>
