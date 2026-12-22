<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { untrack, type Snippet } from "svelte";
  import type { Ajustes, Dispositivo } from "./tipos";

  interface Props {
    tipo: "microfono" | "auriculares";
    ajustes: Ajustes;
    alFallar: (e: unknown) => void;
    /** Va junto a la etiqueta. */
    children?: Snippet;
  }
  const { tipo, ajustes, alFallar, children }: Props = $props();

  let lista: Dispositivo[] = $state([]);
  let elegido = $state(untrack(() => ajustes[tipo]));
  const falta = $derived(elegido && lista.length > 0 && !lista.some((d) => d.id === elegido));

  invoke<[Dispositivo[], Dispositivo[]]>("listar_dispositivos")
    .then(([m, a]) => (lista = untrack(() => tipo) === "microfono" ? m : a))
    .catch((e) => alFallar(e));

  function elegir() {
    const { microfono, auriculares } = ajustes;
    invoke("elegir_dispositivos", { microfono, auriculares, [tipo]: elegido }).catch(alFallar);
  }
</script>

<label class="campo">
  <span class="etiqueta">
    {tipo === "microfono" ? "Tu micrófono" : "Dónde oyes tú los sonidos"}
    {@render children?.()}
  </span>
  <select bind:value={elegido} onchange={elegir}>
    <option value={null}>
      {tipo === "microfono" ? "El predeterminado de Windows" : "La salida predeterminada de Windows"}
    </option>
    {#each lista as d (d.id)}<option value={d.id}>{d.nombre}</option>{/each}
    {#if falta}<option value={elegido}>Desconectado</option>{/if}
  </select>
</label>

<style>
  .etiqueta { display: flex; align-items: center; justify-content: space-between; }
</style>
