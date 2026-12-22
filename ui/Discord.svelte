<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { SvelteSet } from "svelte/reactivity";
  import { bajar, empacar, incluir, leerLista, type Servidor, type SonidoDiscord } from "./discord.ts";
  import Ficha from "./Ficha.svelte";
  import Icono from "./Icono.svelte";
  import Panel from "./Panel.svelte";
  import { plano, type Agregado, type Sonido } from "./tipos";

  interface Props {
    sonidos: Sonido[];
    /** Se llama tras cada sonido agregado. */
    alAgregar: (a: Agregado) => void;
    alCerrar: () => void;
  }
  const { sonidos, alAgregar, alCerrar }: Props = $props();

  /** La última lista se recuerda en este PC para no tener que copiarla cada vez. */
  const GUARDADA = "lista-discord";

  function recordada(): Servidor[] {
    try {
      return JSON.parse(localStorage.getItem(GUARDADA) ?? "[]");
    } catch {
      return [];
    }
  }

  let servidores: Servidor[] = $state.raw(recordada());
  let busqueda = $state("");
  let error = $state("");
  let quedan = $state(0);
  let mirado: { nombre: string; servidor: string } | undefined = $state();
  const elegidos = new SvelteSet<string>();
  const tengo = $derived(new Set(sonidos.map((s) => s.discord)));
  const total = $derived(servidores.reduce((n, s) => n + s.sonidos.length, 0));
  const visibles = $derived.by(() => {
    const b = plano(busqueda);
    if (!b) return servidores;
    return servidores
      .map((s) => (plano(s.nombre).includes(b) ? s : { ...s, sonidos: s.sonidos.filter((x) => plano(x.nombre).includes(b)) }))
      .filter((s) => s.sonidos.length);
  });

  let dialogo: HTMLDialogElement;
  $effect(() => dialogo.showModal());

  function abrir(pegado: string) {
    try {
      servidores = leerLista(pegado);
      localStorage.setItem(GUARDADA, JSON.stringify(servidores));
      elegidos.clear();
      busqueda = error = "";
    } catch (e) {
      error = String(e);
    }
  }

  function pegar() {
    navigator.clipboard.readText().then(abrir, () => (error = "Pulsa Ctrl+V para pegar la lista."));
  }

  function alPegar(e: ClipboardEvent) {
    // En el buscador, pegar es pegar.
    if (e.target instanceof HTMLInputElement) return;
    e.preventDefault();
    abrir(e.clipboardData?.getData("text") ?? "");
  }

  let pedido = 0;
  async function oir(s: SonidoDiscord) {
    const mio = ++pedido;
    error = "";
    try {
      const datos = await bajar(s.id);
      // Si ya pidió otro, este llega tarde.
      if (mio === pedido) await invoke("oir_de_discord", datos);
    } catch (e) {
      error = `${s.nombre}: ${e}`;
    }
  }

  function elegir(id: string) {
    if (tengo.has(id) || quedan) return;
    if (!elegidos.delete(id)) elegidos.add(id);
  }

  async function agregar() {
    const lista = servidores.flatMap((v) => v.sonidos.filter((s) => elegidos.has(s.id)).map((s) => ({ v, s })));
    const fallos: string[] = [];
    error = "";
    quedan = lista.length;
    const iconos = new Map<string, Promise<string | null>>();
    const traer = ({ v, s }: (typeof lista)[number]) => {
      if (!iconos.has(v.id)) iconos.set(v.id, incluir(v.icono));
      const todo = Promise.all([bajar(s.id), incluir(s.emoji), iconos.get(v.id)!]);
      // El fallo se guarda hasta que le toque: así no detiene a los demás.
      return todo.then(([audio, emoji, icono]) => ({ audio, emoji, icono }), (fallo: unknown) => ({ fallo }));
    };
    // Tres descargas a la vez como mucho, para no abusar de Discord. Se agregan en orden.
    const A_LA_VEZ = 3;
    const cola = lista.slice(0, A_LA_VEZ).map(traer);
    for (const [i, { v, s }] of lista.entries()) {
      const r = await cola.shift()!;
      const siguiente = lista[i + A_LA_VEZ];
      if (siguiente) cola.push(traer(siguiente));
      try {
        if ("fallo" in r) throw r.fallo;
        const datos = { id: s.id, nombre: s.nombre, emoji: r.emoji, servidor: v.nombre, icono: r.icono };
        alAgregar(await invoke<Agregado>("agregar_de_discord", empacar(datos, r.audio)));
        elegidos.delete(s.id);
      } catch (e) {
        fallos.push(`${s.nombre}: ${e}`);
      }
      quedan--;
    }
    error = fallos.join(" ");
  }
</script>

<dialog bind:this={dialogo} onclose={alCerrar} onpaste={alPegar} aria-labelledby="titulo-discord" class="grande">
  <header>
    <h2 id="titulo-discord">Importar de Discord</h2>
    {#if servidores.length}
      <span class="nota">{total} sonidos en {servidores.length} {servidores.length === 1 ? "servidor" : "servidores"}</span>
      <button class="plano" onclick={pegar} disabled={!!quedan}>Pegar otra lista</button>
    {/if}
    <button class="plano" onclick={() => dialogo.close()}>Cerrar</button>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if servidores.length}
    <Panel secciones={visibles} etiqueta="Servidores">
      {#snippet barra()}
        <input type="search" placeholder="Buscar sonidos o servidores" aria-label="Buscar en Discord" bind:value={busqueda} />
      {/snippet}
      {#snippet contenido(v)}
        <div class="rejilla">
          {#each v.sonidos as s (s.id)}
            <Ficha nombre={s.nombre} emoji={s.emoji} elegida={elegidos.has(s.id)} apagada={tengo.has(s.id)}
              dato={tengo.has(s.id) ? "Agregado" : undefined}
              alPulsar={() => elegir(s.id)} alMirar={() => (mirado = { nombre: s.nombre, servidor: v.nombre })}>
              {#snippet acciones()}
                <button onclick={() => oir(s)} aria-label="Escuchar {s.nombre}" title="Escuchar solo tú">
                  <Icono nombre="altavoz" />
                </button>
              {/snippet}
            </Ficha>
          {/each}
        </div>
      {/snippet}
      {#snippet vacio()}
        {#if !visibles.length}<p class="nota nada">Nada coincide con «{busqueda.trim()}».</p>{/if}
      {/snippet}
      {#snippet pie()}
        <p class="mirado">
          {#if mirado}<strong>{mirado.nombre}</strong> <span class="nota">{mirado.servidor}</span>
          {:else}<span class="nota">Marca los que quieras. El altavoz los hace sonar solo para ti.</span>{/if}
        </p>
        <button class="fuerte" onclick={agregar} disabled={!elegidos.size || !!quedan}>
          {quedan ? `Agregando, quedan ${quedan}…` : elegidos.size ? `Agregar ${elegidos.size}` : "Agregar"}
        </button>
      {/snippet}
    </Panel>
  {:else}
    <div class="inicio">
      <ol>
        <li>En Discord, con el plugin de Quipboard, escribe <kbd>/quipboard</kbd> en cualquier chat. Eso copia la lista; nadie más lo ve.</li>
        <li>Vuelve aquí y pega la lista.</li>
      </ol>
      <button class="fuerte" onclick={pegar}>Pegar la lista</button>
      <p class="nota">
        ¿Sin plugin? También puedes pegar el enlace de un solo sonido. Quipboard se conecta a internet
        solo en esta pantalla, para bajar audios e imágenes de Discord.
      </p>
    </div>
  {/if}
</dialog>

<style>
  .grande {
    width: min(960px, calc(100vw - 32px));
    height: calc(100vh - 32px);
    padding: 0;
    overflow: hidden;
  }

  .grande[open] { display: flex; flex-direction: column; }

  header { display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: center; padding: 14px 16px 6px; }

  header .nota { margin-right: auto; }

  h2:has(+ button) { margin-right: auto; }

  .error { max-height: 25vh; padding: 10px 16px; margin-top: 12px; overflow: auto; color: var(--tinta); background: var(--fallo); }

  .inicio { display: grid; gap: 20px; max-width: 520px; padding: 24px; margin: auto; justify-items: start; }

  ol { display: grid; gap: 10px; padding-left: 22px; margin: 0; font-size: 17px; }

  kbd { padding: 2px 7px; font: inherit; font-weight: 600; background: var(--hueco); border-radius: 5px; }

  .mirado { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .nada { padding: 24px 0; text-align: center; }
</style>
