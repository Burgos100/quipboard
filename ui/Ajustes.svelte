<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import Atajo from "./Atajo.svelte";
  import LimpiarVoz from "./LimpiarVoz.svelte";
  import Medidor from "./Medidor.svelte";
  import Selector from "./Selector.svelte";
  import { ESTADOS, type Ajustes, type Estado } from "./tipos";

  interface Props {
    ajustes: Ajustes;
    ocupados: string[];
    estado: Estado;
    nivel: number;
    alRepetirGuia: () => void;
    alCapturar: (activa: boolean) => void;
    alFallar: (e: unknown) => void;
    alCerrar: () => void;
  }
  const { ajustes, ocupados, estado, nivel, alRepetirGuia, alCapturar, alFallar, alCerrar }: Props = $props();

  let dialogo: HTMLDialogElement;

  $effect(() => dialogo.showModal());

  function atajos(cambio: { cortar?: string | null; guardar?: string | null; rueda?: string | null }) {
    const { atajo_cortar: cortar, atajo_guardar: guardar, atajo_rueda: rueda } = ajustes;
    invoke("atajos_generales", { cortar, guardar, rueda, ...cambio }).catch(alFallar);
  }

  /** Texto de la fila de actualizaciones; `version` está cuando hay una nueva. */
  let actualizacion: { texto: string; version?: string; ocupada?: boolean } = $state({ texto: "" });

  async function buscar() {
    actualizacion = { texto: "Buscando…", ocupada: true };
    try {
      const version = (await invoke<string | null>("buscar_version")) ?? undefined;
      actualizacion = version
        ? { version, texto: `Hay una versión nueva: ${version}. Quipboard se cerrará y se volverá a abrir; mientras tanto, no te oirán.` }
        : { texto: "Ya tienes la última versión." };
    } catch (e) {
      actualizacion = { texto: String(e) };
    }
  }

  async function actualizar() {
    const { version } = actualizacion;
    actualizacion = { version, texto: `Descargando la ${version}…`, ocupada: true };
    await invoke("actualizar").catch((e) => (actualizacion = { version, texto: String(e) }));
  }

  const ocupado = (a: string | null) => !!a && ocupados.includes(a);
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-ajustes">
  <div class="contenido">
    <h2 id="titulo-ajustes">Ajustes</h2>
    <p role="status"><strong>{ESTADOS[estado].titulo}.</strong> {ESTADOS[estado].ayuda}</p>
    <Selector tipo="microfono" {ajustes} {alFallar}><Medidor {nivel} /></Selector>
    <LimpiarVoz {ajustes} {alFallar} />
    <Selector tipo="auriculares" {ajustes} {alFallar} />
    <div class="par">
      <Atajo etiqueta="Atajo para cortar todo" clave="cortar" atajo={ajustes.atajo_cortar}
        ocupado={ocupado(ajustes.atajo_cortar)} alCambiar={(cortar) => atajos({ cortar })} />
      <Atajo etiqueta="Atajo para guardar lo último" clave="guardar" atajo={ajustes.atajo_guardar}
        ocupado={ocupado(ajustes.atajo_guardar)} alCambiar={(guardar) => atajos({ guardar })} />
    </div>
    <p class="nota">El atajo de cada sonido se elige al editarlo.</p>
    <Atajo etiqueta="Tecla de la rueda de sonidos" clave="rueda" atajo={ajustes.atajo_rueda}
      ocupado={ocupado(ajustes.atajo_rueda)} alCambiar={(rueda) => atajos({ rueda })} />
    <p class="nota">
      Mantenla, mueve el ratón hacia un sonido y suelta. Salen tus primeros ocho favoritos.
    </p>
    <label>
      <input type="checkbox" checked={ajustes.captura} onclick={(e) => {
        // La casilla cambia cuando el cambio es real; activar pide antes una confirmación.
        e.preventDefault();
        alCapturar(!ajustes.captura);
      }} />
      Recordar los últimos 10 segundos de lo que suena en el PC
    </label>
    <div class="version">
      <button class="plano" disabled={actualizacion.ocupada} onclick={actualizacion.version ? actualizar : buscar}>
        {actualizacion.version ? "Actualizar ahora" : "Buscar actualizaciones"}
      </button>
      <p class="nota" role="status">{actualizacion.texto}</p>
    </div>
    <p class="nota">
      Quipboard usa VB-CABLE, una app gratuita (donationware) de VB-Audio: www.vb-cable.com
    </p>
    <div class="acciones">
      <button class="plano" onclick={() => invoke("abrir_enlace", { enlace: "licencias" }).catch(alFallar)}>
        Licencias
      </button>
      <button class="plano aparte" onclick={alRepetirGuia}>Repetir la guía</button>
      <button class="fuerte" onclick={() => dialogo.close()}>Listo</button>
    </div>
  </div>
</dialog>

<style>
  .version { display: flex; gap: 12px; align-items: center; }

  .version button { flex: none; }

  .version p { margin: 0; }
</style>
