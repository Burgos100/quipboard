<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { ESTADOS, type Ajustes, type Dispositivo, type Estado } from "./tipos";

  interface Props {
    ajustes: Ajustes;
    estado: Estado;
    alFallar: (e: unknown) => void;
    alCerrar: () => void;
  }
  const { ajustes, estado, alFallar, alCerrar }: Props = $props();

  let microfonos: Dispositivo[] = $state([]);
  let auriculares: Dispositivo[] = $state([]);
  let microfono = $state(untrack(() => ajustes.microfono));
  let salida = $state(untrack(() => ajustes.auriculares));
  let dialogo: HTMLDialogElement;

  $effect(() => {
    dialogo.showModal();
    invoke<[Dispositivo[], Dispositivo[]]>("listar_dispositivos")
      .then(([m, a]) => ([microfonos, auriculares] = [m, a]))
      .catch(alFallar);
  });

  function elegir() {
    ajustes.microfono = microfono;
    ajustes.auriculares = salida;
    invoke("elegir_dispositivos", { microfono, auriculares: salida }).catch(alFallar);
  }

  const falta = (id: string | null, lista: Dispositivo[]) => id && !lista.some((d) => d.id === id);
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-ajustes">
  <div class="contenido">
    <h2 id="titulo-ajustes">Sonido</h2>
    <p role="status"><strong>{ESTADOS[estado].titulo}.</strong> {ESTADOS[estado].ayuda}</p>
    <label class="campo">
      Tu micrófono
      <select bind:value={microfono} onchange={elegir}>
        <option value={null}>El predeterminado de Windows</option>
        {#each microfonos as d (d.id)}<option value={d.id}>{d.nombre}</option>{/each}
        {#if falta(microfono, microfonos)}<option value={microfono}>Desconectado</option>{/if}
      </select>
    </label>
    <label class="campo">
      Dónde oyes tú los sonidos
      <select bind:value={salida} onchange={elegir}>
        <option value={null}>La salida predeterminada de Windows</option>
        {#each auriculares as d (d.id)}<option value={d.id}>{d.nombre}</option>{/each}
        {#if falta(salida, auriculares)}<option value={salida}>Desconectado</option>{/if}
      </select>
    </label>
    <p class="nota">
      Metebulla usa VB-CABLE, una app gratuita (donationware) de VB-Audio: www.vb-cable.com
    </p>
    <div class="acciones">
      <button class="fuerte" onclick={() => dialogo.close()}>Listo</button>
    </div>
  </div>
</dialog>
