<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import Atajo from "./Atajo.svelte";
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

  function atajos(cortar: string | null, guardar: string | null) {
    invoke("atajos_generales", { cortar, guardar }).catch(alFallar);
  }

  const ocupado = (a: string | null) => !!a && ocupados.includes(a);
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-ajustes">
  <div class="contenido">
    <h2 id="titulo-ajustes">Ajustes</h2>
    <p role="status"><strong>{ESTADOS[estado].titulo}.</strong> {ESTADOS[estado].ayuda}</p>
    <Selector tipo="microfono" {ajustes} {alFallar}><Medidor {nivel} /></Selector>
    <Selector tipo="auriculares" {ajustes} {alFallar} />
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
      <button class="plano" onclick={() => invoke("abrir_enlace", { enlace: "licencias" }).catch(alFallar)}>
        Licencias
      </button>
      <button class="plano aparte" onclick={alRepetirGuia}>Repetir la guía</button>
      <button class="fuerte" onclick={() => dialogo.close()}>Listo</button>
    </div>
  </div>
</dialog>
