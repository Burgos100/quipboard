<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import Atajo from "./Atajo.svelte";
  import Medidor from "./Medidor.svelte";
  import { ESTADOS, type Ajustes, type Dispositivo, type Estado } from "./tipos";

  interface Props {
    ajustes: Ajustes;
    ocupados: string[];
    estado: Estado;
    nivel: number;
    alCapturar: (activa: boolean) => void;
    alFallar: (e: unknown) => void;
    alCerrar: () => void;
  }
  const { ajustes, ocupados, estado, nivel, alCapturar, alFallar, alCerrar }: Props = $props();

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
    invoke("elegir_dispositivos", { microfono, auriculares: salida }).catch(alFallar);
  }

  function atajos(cortar: string | null, guardar: string | null) {
    invoke("atajos_generales", { cortar, guardar }).catch(alFallar);
  }

  const falta = (id: string | null, lista: Dispositivo[]) => id && !lista.some((d) => d.id === id);
  const ocupado = (a: string | null) => !!a && ocupados.includes(a);
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-ajustes">
  <div class="contenido">
    <h2 id="titulo-ajustes">Ajustes</h2>
    <p role="status"><strong>{ESTADOS[estado].titulo}.</strong> {ESTADOS[estado].ayuda}</p>
    <label class="campo">
      <span class="voz">Tu micrófono <Medidor {nivel} /></span>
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
    <div class="par">
      <Atajo etiqueta="Atajo para cortar todo" clave="cortar" atajo={ajustes.atajo_cortar}
        ocupado={ocupado(ajustes.atajo_cortar)} alCambiar={(a) => atajos(a, ajustes.atajo_guardar)} />
      <Atajo etiqueta="Atajo para guardar lo último" clave="guardar" atajo={ajustes.atajo_guardar}
        ocupado={ocupado(ajustes.atajo_guardar)} alCambiar={(a) => atajos(ajustes.atajo_cortar, a)} />
    </div>
    <p class="nota">El atajo de cada sonido se elige al editarlo.</p>
    <label>
      <input type="checkbox" checked={ajustes.captura} onclick={(e) => {
        // La casilla cambia cuando el cambio es real; activar pide antes una confirmación.
        e.preventDefault();
        alCapturar(!ajustes.captura);
      }} />
      Recordar los últimos 10 segundos de lo que suena en el PC
    </label>
    <p class="nota">
      Quipboard usa VB-CABLE, una app gratuita (donationware) de VB-Audio: www.vb-cable.com
    </p>
    <div class="acciones">
      <button class="fuerte" onclick={() => dialogo.close()}>Listo</button>
    </div>
  </div>
</dialog>

<style>
  .voz { display: flex; align-items: center; justify-content: space-between; }
</style>
