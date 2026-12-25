<script lang="ts" module>
  export const PASOS = 5;
</script>

<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { tick, untrack } from "svelte";
  import LimpiarVoz from "./LimpiarVoz.svelte";
  import Medidor from "./Medidor.svelte";
  import Selector from "./Selector.svelte";
  import type { Ajustes } from "./tipos";

  interface Props {
    ajustes: Ajustes;
    nivel: number;
    alFallar: (e: unknown) => void;
    alCerrar: () => void;
  }
  const { ajustes, nivel, alFallar, alCerrar }: Props = $props();

  let paso = $state(untrack(() => (ajustes.guia < PASOS ? ajustes.guia : 0)));
  let cable = $state({ instalado: false, es_altavoz: false, incluido: false });
  let instalando = $state(false);
  /** Se instaló en esta sesión: falta reiniciar. */
  let recien = $state(false);
  let voz = $state(false);
  let campana = $state(false);
  let probando = $state(false);
  let prueba: { voz: boolean; sonido: boolean } | undefined = $state();
  let dialogo: HTMLDialogElement;
  let titulo: HTMLElement;

  /** Lo que este paso debía conseguir ya está comprobado. */
  const listo = $derived(
    [cable.instalado, voz, campana && !cable.es_altavoz, !!prueba?.voz && prueba.sonido, true][paso],
  );

  $effect(() => dialogo.showModal());
  // Nadie tiene que avisar que ya instaló el cable: se mira cada poco.
  $effect(() => {
    const mirar = () => invoke<typeof cable>("estado_cable").then((c) => (cable = c), alFallar);
    mirar();
    const reloj = setInterval(mirar, 2000);
    return () => clearInterval(reloj);
  });
  $effect(() => {
    // -36 dB: hablar cerca lo supera y el ruido de la pieza, no.
    if (paso === 1 && nivel > 0.4) voz = true;
  });

  const abrir = (enlace: string) => invoke("abrir_enlace", { enlace }).catch(alFallar);

  async function ir(a: number) {
    invoke("guardar_paso", { paso: a }).catch(alFallar);
    if (a >= PASOS) {
      dialogo.close();
      return;
    }
    paso = a;
    prueba = undefined;
    await tick();
    titulo.focus();
  }

  async function instalar() {
    instalando = true;
    try {
      await invoke("instalar_cable");
      recien = true;
    } catch (e) {
      alFallar(e);
    }
    instalando = false;
  }

  async function probar() {
    probando = true;
    prueba = undefined;
    try {
      prueba = await invoke("prueba_completa");
    } catch (e) {
      alFallar(e);
    }
    probando = false;
  }
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-guia">
  <div class="contenido">
    <div>
      <p class="nota">Paso {paso + 1} de {PASOS}</p>
      <h2 id="titulo-guia" tabindex="-1" bind:this={titulo}>
        {["Instala el cable de audio", "Prueba tu micrófono", "Prueba tus audífonos",
          "Escucha lo que oirán los demás", "Elige CABLE Output en tu chat"][paso]}
      </h2>
    </div>

    {#if paso === 0}
      <p>
        Quipboard mete tus sonidos en el chat de voz por medio de VB-CABLE, una app de VB-Audio
        (www.vb-cable.com). Es donationware: si te sirve, puedes donarles.
      </p>
      {#if recien}
        <p class="bien" role="status">El instalador de VB-CABLE terminó.</p>
        <p>Reinicia el PC para que Windows lo active y vuelve a abrir Quipboard: seguirás desde aquí.</p>
      {:else if cable.instalado}
        <p class="bien" role="status">VB-CABLE ya está instalado.</p>
      {:else if cable.incluido}
        <p>Windows te pedirá permiso para instalarlo. Al terminar tendrás que reiniciar el PC.</p>
        <button class="fuerte" disabled={instalando} onclick={instalar}>
          {instalando ? "Instalando…" : "Instalar VB-CABLE"}
        </button>
        <button class="plano" onclick={() => abrir("vb_cable")}>Conocer VB-CABLE o donar</button>
      {:else}
        <ol>
          <li>Descárgalo de su web y extrae todo el zip en una carpeta.</li>
          <li>Haz clic derecho en «VBCABLE_Setup_x64», elige «Ejecutar como administrador» y pulsa «Install Driver».</li>
          <li>Reinicia el PC y vuelve a abrir Quipboard: seguirás desde aquí.</li>
        </ol>
        <button class="fuerte" onclick={() => abrir("vb_cable")}>Abrir la web de VB-CABLE</button>
      {/if}
    {:else if paso === 1}
      <p>Elige el micrófono con el que hablas y di algo.</p>
      <Selector tipo="microfono" {ajustes} {alFallar}><Medidor {nivel} /></Selector>
      {#if voz}
        <p class="bien" role="status">Te escucho.</p>
      {:else}
        <p>
          ¿La barra no se mueve? Elige otro micrófono o revisa que Windows permita usarlo a las
          aplicaciones de escritorio.
        </p>
        <button class="plano" onclick={() => abrir("permiso_microfono")}>Abrir permisos del micrófono</button>
      {/if}
    {:else if paso === 2}
      {#if cable.es_altavoz}
        <p role="status">
          Windows está usando el cable como altavoz, por eso no oyes nada. En la configuración de sonido,
          elige tus audífonos como salida.
        </p>
        <button class="fuerte" onclick={() => abrir("sonido_windows")}>Abrir sonido de Windows</button>
      {/if}
      <Selector tipo="auriculares" {ajustes} {alFallar} />
      <button class="plano" onclick={() => {
        campana = true;
        invoke("probar_auriculares").catch(alFallar);
      }}>Hacer sonar una campana</button>
      {#if campana}
        <p role="status">Si no la oyes, elige otra salida y vuelve a probar.</p>
      {/if}
    {:else if paso === 3}
      <p>
        Pulsa el botón y habla durante tres segundos; después sonará una campana. Si estás en una llamada,
        los demás también la oirán.
      </p>
      <button class={prueba ? "plano" : "fuerte"} disabled={probando} onclick={probar}>
        {probando ? "Habla ahora…" : prueba ? "Probar otra vez" : "Empezar la prueba"}
      </button>
      {#if prueba}
        <div role="status" class="resultado">
          <p class={{ bien: prueba.voz }}>
            {prueba.voz ? "Tu voz llega." : "No se oyó tu voz. Habla más cerca o vuelve al paso del micrófono."}
          </p>
          <p class={{ bien: prueba.sonido }}>
            {prueba.sonido
              ? "Los sonidos llegan."
              : "No se oyó la campana. Sube «Para los demás», abajo en la ventana principal."}
          </p>
        </div>
        <button class="plano" onclick={() => invoke("oir_prueba").catch(alFallar)}>
          Escuchar lo que oirían
        </button>
      {/if}
    {:else}
      <ul>
        <li>En los ajustes de voz de Discord, elige «CABLE Output» como dispositivo de entrada.</li>
        <li>
          Ahí mismo, elige el perfil de entrada «Estudio». Si no aparece, apaga la supresión de ruido, la
          cancelación de eco, la ganancia automática y la sensibilidad automática: borran todo lo que no
          parece una voz.
        </li>
        <li>
          En un juego, elígelo en sus ajustes de voz. Si no deja, ponlo como micrófono predeterminado de
          Windows, pero antes elige el tuyo por su nombre en el paso 2.
        </li>
      </ul>
      <LimpiarVoz {ajustes} {alFallar} />
      <p>
        <strong>Deja Quipboard abierto mientras uses CABLE Output:</strong> tu voz pasa por aquí. Para dejar
        de usarlo, vuelve a elegir tu micrófono de siempre.
      </p>
    {/if}

    <div class="acciones">
      {#if paso === 0}
        <button class="plano aparte" onclick={() => ir(PASOS)}>Saltar la guía</button>
      {:else}
        <button class="plano aparte" onclick={() => ir(paso - 1)} disabled={probando}>Atrás</button>
      {/if}
      <button class={listo ? "fuerte" : "plano"} onclick={() => ir(paso + 1)} disabled={probando}>
        {paso === PASOS - 1 ? "Empezar a usarla" : !listo ? "Seguir igual" : paso === 2 ? "La oí, seguir" : "Seguir"}
      </button>
    </div>
  </div>
</dialog>

<style>
  h2:focus-visible { outline: none; }

  ol, ul { display: grid; gap: 8px; padding-left: 20px; margin: 0; }

  .contenido > button { justify-self: start; }

  .resultado { display: grid; gap: 6px; }

  .bien { font-weight: 600; }

  .bien::before { content: "✓ "; }
</style>
