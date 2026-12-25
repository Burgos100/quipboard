<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { encode } from "uqr";
  import { temaGuardado } from "./temas";

  interface Props {
    /** Sin clave, el mando está apagado. */
    clave: string | null;
    alCerrar: () => void;
  }
  const { clave, alCerrar }: Props = $props();

  let direccion: string | null = $state(null);
  let error = $state("");
  let ocupado = $state(false);
  let copiado = $state(false);
  let dialogo: HTMLDialogElement;

  // La clave va tras el #: el navegador no la envía al pedir la página.
  const enlace = $derived(clave && direccion ? `http://${direccion}/#${clave}.${temaGuardado()}` : "");
  const codigo = $derived(enlace ? encode(enlace, { border: 3 }) : undefined);
  const trazo = $derived(codigo?.data.flatMap((fila, y) => fila.map((n, x) => (n ? `M${x} ${y}h1v1h-1z` : ""))).join(""));

  $effect(() => dialogo.showModal());
  $effect(() => {
    if (clave) invoke<string | null>("direccion_celular").then((d) => {
      direccion = d;
      error = d ? "" : "Este PC no está conectado a ninguna red.";
    });
  });

  async function usar(activo: boolean) {
    error = "";
    ocupado = true;
    await invoke("usar_celular", { activo }).catch((e) => (error = String(e)));
    ocupado = false;
  }

  async function copiar() {
    await navigator.clipboard.writeText(enlace);
    copiado = true;
    setTimeout(() => (copiado = false), 2000);
  }
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-celular">
  <div class="contenido">
    <h2 id="titulo-celular">Tu celular de mando</h2>
    {#if clave}
      {#if codigo}
        <svg viewBox="0 0 {codigo.size} {codigo.size}" role="img" aria-label="Código para vincular el celular"><path d={trazo} /></svg>
      {/if}
      <p>Escanéalo con la cámara del celular, conectado al <strong>mismo wifi</strong> que este PC. Guarda la página en tu pantalla de inicio para volver a usarla.</p>
      <p class="nota">
        Si no carga, revisa dos cosas en Windows: que tu red de casa esté como «Red privada» y que el firewall permita Quipboard en redes privadas.
      </p>
      <p class="nota">Quien tenga este código puede tocar tus sonidos: no lo compartas ni lo uses en un wifi público.</p>
    {:else}
      <p>Toca tus sonidos desde el teléfono, sin instalar nada. Funciona solo dentro de tu wifi, mientras Quipboard esté abierto.</p>
      <p class="nota">Al encenderlo, Windows puede preguntar si permites a Quipboard usar la red. Acéptalo para redes privadas.</p>
    {/if}
    {#if error}<p role="alert">{error}</p>{/if}
    <div class="acciones">
      {#if clave}
        <button class="plano aparte" disabled={ocupado} onclick={() => usar(false)}
          title="También desvincula los celulares que ya lo usan">Apagar</button>
        <button class="plano" disabled={!enlace} onclick={() => copiar().catch((e) => (error = String(e)))}>
          {copiado ? "Copiado" : "Copiar enlace"}
        </button>
        <button class="fuerte" onclick={() => dialogo.close()}>Listo</button>
      {:else}
        <button class="plano" onclick={() => dialogo.close()}>Ahora no</button>
        <button class="fuerte" disabled={ocupado} onclick={() => usar(true)}>Encender</button>
      {/if}
    </div>
  </div>
</dialog>

<style>
  /* Blanco y negro en todos los temas: así lo lee cualquier cámara. */
  svg { width: min(100%, 230px); margin: 0 auto; background: #fff; border-radius: var(--radio); }
</style>
