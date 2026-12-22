<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import Ajustes from "./Ajustes.svelte";
  import Boton from "./Boton.svelte";
  import Editor from "./Editor.svelte";
  import Guia, { PASOS } from "./Guia.svelte";
  import Medidor from "./Medidor.svelte";
  import { ESTADOS, type Categoria, type Estado, type Fallo, type Sonido, type Vista } from "./tipos";

  let vista: Vista | undefined = $state();
  let estado: Estado = $state("en_vivo");
  let elegida: string | null = $state(null);
  let busqueda = $state("");
  let editando: Sonido | undefined = $state();
  let categoriaAbierta: { id: string | null; nombre: string } | undefined = $state();
  let verAjustes = $state(false);
  let verBandeja = $state(false);
  let verCaptura = $state(false);
  let verGuia = $state(false);
  let nivel = $state(0);
  /** La página no se entera por sí sola de que su ventana está escondida. */
  let visible = true;
  let mensaje = $state("");
  let arrastrando = $state(false);
  let importando = $state(0);
  let avisos: string[] = $state([]);
  let sonando: Record<string, { turno: number; ms: number }> = $state({});
  let turno = 0;

  const visibles = $derived.by(() => {
    const plano = (t: string) => t.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
    return (vista?.sonidos ?? []).filter(
      (s) => (!elegida || s.categoria === elegida) && plano(s.nombre).includes(plano(busqueda.trim())),
    );
  });

  const avisar = (e: unknown) => avisos.push(String(e));

  async function cargar() {
    vista = await invoke<Vista>("abrir_biblioteca");
    if (elegida && !vista.categorias.some((c) => c.id === elegida)) elegida = null;
  }

  /** Ejecuta un cambio y vuelve a leer: lo que se ve es siempre lo guardado. */
  async function cambiar(orden: string, args: Record<string, unknown>) {
    try {
      return await invoke(orden, args);
    } catch (e) {
      avisar(e);
    } finally {
      await cargar().catch(avisar);
    }
  }

  function marcar(id: string, ms: number) {
    const mio = ++turno;
    sonando[id] = { turno: mio, ms };
    if (ms) setTimeout(() => sonando[id]?.turno === mio && delete sonando[id], ms);
  }

  async function importar(rutas: string[]) {
    if (!rutas.length) return;
    importando += rutas.length;
    // De a uno, para que los botones aparezcan a medida que están listos.
    for (const ruta of rutas) {
      const fallos = (await cambiar("importar", { rutas: [ruta], categoria: elegida })) as Fallo[] | undefined;
      for (const f of fallos ?? []) avisar(`${f.archivo}: ${f.motivo}`);
      importando--;
    }
  }

  async function elegirArchivos() {
    const rutas = await open({
      multiple: true,
      title: "Agregar sonidos",
      filters: [{ name: "Audio", extensions: ["wav", "mp3", "flac", "ogg", "m4a"] }],
    });
    await importar(rutas ?? []);
  }

  async function guardarCategoria(e: SubmitEvent) {
    e.preventDefault();
    const { id, nombre } = categoriaAbierta!;
    categoriaAbierta = undefined;
    if (id) await cambiar("renombrar_categoria", { id, nombre });
    else elegida = ((await cambiar("crear_categoria", { nombre })) as string | undefined) ?? elegida;
  }

  function volumen(guardar: boolean) {
    const { volumen_mi: mi, volumen_demas: demas } = vista!.ajustes;
    invoke("volumenes", { mi, demas, guardar }).catch(avisar);
  }

  /** Encenderla se explica antes: graba también a otras personas. */
  function capturar(activa: boolean) {
    if (activa) verCaptura = true;
    else cambiar("activar_captura", { activa });
  }

  async function mostrarGuardado(id: string) {
    elegida = null;
    busqueda = "";
    await cargar();
    await tick();
    document.getElementById(`s-${id}`)?.scrollIntoView({ block: "center" });
    mensaje = `Guardado: «${vista?.sonidos.find((s) => s.id === id)?.nombre}»`;
    setTimeout(() => (mensaje = ""), 4000);
  }

  function cerrarEditor() {
    const { id } = editando!;
    editando = undefined;
    return id;
  }

  const modal = (d: HTMLDialogElement) => d.showModal();

  const editarCategoria = (c: Categoria) => (categoriaAbierta = { ...c });

  cargar()
    .then(() => {
      if (vista?.aviso) avisar(vista.aviso);
      verGuia = !!vista && vista.ajustes.guia < PASOS;
    })
    .catch(avisar);
  listen<Estado>("estado", (e) => (estado = e.payload));
  invoke<Estado>("estado").then((e) => (estado = e));
  listen<{ id: string; ms: number }>("suena", (e) => marcar(e.payload.id, e.payload.ms));
  listen("corte", () => (sonando = {}));
  listen("cambio", () => cargar().catch(avisar));
  listen<string>("aviso", (e) => avisar(e.payload));
  listen<string>("guardado", (e) => mostrarGuardado(e.payload).catch(avisar));
  listen<boolean>("visible", (e) => (visible = e.payload));
  setInterval(async () => {
    if (!visible) return;
    const pico = await invoke<number>("nivel_microfono");
    // De -60 a 0 dB; baja poco a poco para que se pueda leer.
    nivel = Math.max((20 * Math.log10(pico) + 60) / 60, nivel - 0.06, 0);
  }, 80);
  listen("explicar_bandeja", () => (verBandeja = true));
  getCurrentWebview().onDragDropEvent(({ payload: p }) => {
    arrastrando = p.type === "enter" || p.type === "over";
    if (p.type === "drop") importar(p.paths);
  });
</script>

<div class="carcasa">
  <header>
    <h1>Quipboard</h1>
    <button class={["estado", { vivo: estado === "en_vivo" }]} onclick={() => (verAjustes = true)}>
      <span class="piloto" aria-hidden="true"></span>{ESTADOS[estado].titulo}
    </button>
    <Medidor {nivel} />
    <button class="plano" onclick={() => (verAjustes = true)}>Ajustes</button>
    <button class="fuerte" onclick={elegirArchivos}>Agregar</button>
  </header>

  {#if avisos.length}
    <div class="avisos" role="alert">
      <ul>
        {#each avisos as a, i (i)}<li>{a}</li>{/each}
      </ul>
      <button class="plano" onclick={() => (avisos = [])}>Entendido</button>
    </div>
  {/if}

  {#if vista?.sonidos.length}
    <nav aria-label="Categorías">
      <button class="pestana" aria-pressed={!elegida} onclick={() => (elegida = null)}>Todos</button>
      {#each vista.categorias as c (c.id)}
        <button
          class="pestana"
          aria-pressed={elegida === c.id}
          onclick={() => (elegida === c.id ? editarCategoria(c) : (elegida = c.id))}
          oncontextmenu={() => editarCategoria(c)}
          title={elegida === c.id ? "Pulsa otra vez para cambiarla" : undefined}
        >{c.nombre}</button>
      {/each}
      <button class="pestana" onclick={() => (categoriaAbierta = { id: null, nombre: "" })}>Nueva categoría</button>
      <input type="search" placeholder="Buscar" aria-label="Buscar sonidos" bind:value={busqueda} />
    </nav>
  {/if}

  <main class={{ arrastrando }}>
    {#if arrastrando}
      <p class="centro grande">Suelta para agregar</p>
    {:else if vista && !vista.sonidos.length && !importando}
      <div class="centro">
        <p class="grande">Suelta aquí tus audios</p>
        <p class="nota">WAV, MP3, FLAC, OGG o M4A, de hasta 5 minutos</p>
        <button class="fuerte" onclick={elegirArchivos}>Elegir archivos</button>
      </div>
    {:else}
      <div class="botonera">
        {#each visibles as s (s.id)}
          <Boton
            sonido={s}
            suena={sonando[s.id]}
            ocupado={!!s.atajo && !!vista?.ocupados.includes(s.atajo)}
            alPulsar={() => invoke("sonar", { id: s.id }).catch(avisar)}
            alEditar={() => (editando = s)}
          />
        {/each}
        {#if importando}<p class="cargando" role="status">Agregando {importando}…</p>{/if}
      </div>
      {#if vista && !visibles.length && !importando}
        <p class="centro nota">
          {busqueda.trim()
            ? `Ningún sonido se llama «${busqueda.trim()}».`
            : "Esta categoría está vacía. Suelta audios aquí para agregarlos a ella."}
        </p>
      {/if}
    {/if}
  </main>

  {#if mensaje}<p class="mensaje" role="status">{mensaje}</p>{/if}

  {#if vista}
    <footer>
      <label>
        Para mí
        <input type="range" min="0" max="1" step="0.01" bind:value={vista.ajustes.volumen_mi}
          oninput={() => volumen(false)} onchange={() => volumen(true)} />
      </label>
      <label>
        Para los demás
        <input type="range" min="0" max="1" step="0.01" bind:value={vista.ajustes.volumen_demas}
          oninput={() => volumen(false)} onchange={() => volumen(true)} />
      </label>
      {#if vista.ajustes.captura}
        <button class="plano guardar vivo" onclick={() => invoke("guardar_ultimo").catch(avisar)}>
          <span class="piloto" aria-hidden="true"></span>Guardar los últimos 10 s
        </button>
      {:else}
        <button class="plano guardar" onclick={() => capturar(true)}>Guardar lo último…</button>
      {/if}
      <button class="cortar" onclick={() => invoke("cortar_todo").catch(avisar)}>Cortar todo</button>
    </footer>
  {/if}
</div>

{#if editando}
  <Editor
    sonido={editando}
    categorias={vista?.categorias ?? []}
    ocupados={vista?.ocupados ?? []}
    alGuardar={(cambios) => cambiar("editar_sonido", { id: cerrarEditor(), cambios })}
    alEliminar={() => {
      const id = cerrarEditor();
      delete sonando[id];
      cambiar("eliminar_sonido", { id });
    }}
    alCerrar={() => (editando = undefined)}
  />
{/if}

{#if verAjustes && vista}
  <Ajustes ajustes={vista.ajustes} ocupados={vista.ocupados} {estado} {nivel} alCapturar={capturar}
    alRepetirGuia={() => {
      verAjustes = false;
      verGuia = true;
    }}
    alFallar={avisar} alCerrar={() => (verAjustes = false)} />
{/if}

{#if categoriaAbierta}
  {const c = $derived(categoriaAbierta)}
  <dialog {@attach modal} onclose={() => (categoriaAbierta = undefined)} aria-labelledby="titulo-categoria">
    <form onsubmit={guardarCategoria}>
      <h2 id="titulo-categoria">{c.id ? "Cambiar categoría" : "Nueva categoría"}</h2>
      <label class="campo">
        Nombre
        <input type="text" bind:value={c.nombre} maxlength="60" required />
      </label>
      {#if c.id}<p class="nota">Si la eliminas, sus sonidos se conservan en «Todos».</p>{/if}
      <div class="acciones">
        {#if c.id}
          <button type="button" class="plano aparte" onclick={() => {
            const { id } = c;
            categoriaAbierta = undefined;
            cambiar("eliminar_categoria", { id });
          }}>Eliminar</button>
        {/if}
        <button type="button" class="plano" onclick={() => (categoriaAbierta = undefined)}>Cancelar</button>
        <button class="fuerte">Guardar</button>
      </div>
    </form>
  </dialog>
{/if}

{#if verGuia && vista}
  <Guia ajustes={vista.ajustes} {nivel} alFallar={avisar} alCerrar={() => (verGuia = false)} />
{/if}

{#if verCaptura}
  <dialog {@attach modal} onclose={() => (verCaptura = false)} aria-labelledby="titulo-captura">
    <div class="contenido">
      <h2 id="titulo-captura">Guardar lo último que sonó</h2>
      <p>
        Quipboard recordará los últimos 10 segundos de lo que suena en tu PC: juegos, videos y también
        las voces de tus amigos. Tu micrófono no se graba. Nada llega al disco hasta que tú lo guardes.
      </p>
      <p>Avisa a los demás antes de grabarlos, y desactívalo en llamadas privadas o de trabajo.</p>
      <div class="acciones">
        <button class="plano" onclick={() => (verCaptura = false)}>Ahora no</button>
        <button class="fuerte" onclick={() => {
          verCaptura = false;
          cambiar("activar_captura", { activa: true });
        }}>Activar</button>
      </div>
    </div>
  </dialog>
{/if}

{#if verBandeja}
  <dialog {@attach modal} onclose={() => (verBandeja = false)} aria-labelledby="titulo-bandeja">
    <div class="contenido">
      <h2 id="titulo-bandeja">Quipboard seguirá abierto</h2>
      <p>
        Tu voz pasa por aquí: si se cierra del todo, tus amigos dejan de oírte. Quedará junto al reloj.
        Para salir de verdad, haz clic derecho en su icono y vuelve a elegir tu micrófono en Discord.
      </p>
      <div class="acciones">
        <button class="plano" onclick={() => (verBandeja = false)}>Volver</button>
        <button class="fuerte" onclick={() => {
          verBandeja = false;
          invoke("ocultar").catch(avisar);
        }}>Ocultar ventana</button>
      </div>
    </div>
  </dialog>
{/if}

<style>
  .carcasa {
    display: flex;
    flex-direction: column;
    height: 100vh;
  }

  header, nav, footer {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 14px 22px;
  }

  h1 {
    margin: 0 auto 0 0;
    font: 800 32px/1 var(--condensada);
  }

  .estado {
    display: flex;
    gap: 9px;
    align-items: center;
    padding: 7px 12px;
    font-weight: 600;
    background: none;
    border: 0;
    border-radius: 6px;
  }

  .estado:hover { background: #ffffff12; }

  .avisos {
    display: flex;
    gap: 16px;
    align-items: start;
    max-height: 30vh;
    padding: 12px 22px;
    overflow: auto;
    color: var(--tinta);
    background: #f0a893;
  }

  .avisos ul { flex: 1; padding: 0; margin: 6px 0; list-style: none; user-select: text; }

  .avisos button { border-color: var(--tinta); }

  nav { flex-wrap: wrap; gap: 4px; padding-top: 0; }

  .pestana {
    max-width: 200px;
    padding: 6px 12px;
    overflow: hidden;
    color: var(--apagado);
    text-overflow: ellipsis;
    white-space: nowrap;
    background: none;
    border: 0;
    border-radius: 6px;
  }

  .pestana:hover { color: var(--texto); }

  .pestana[aria-pressed="true"] { font-weight: 600; color: var(--texto); background: var(--hueco); }

  nav input { width: 170px; margin-left: auto; }

  /* La bandeja hundida donde van montados los botones. */
  main {
    position: relative;
    flex: 1;
    min-height: 0;
    padding: 22px;
    overflow-y: auto;
    background: var(--hueco);
    box-shadow: inset 0 6px 12px -6px #000a, inset 0 -6px 12px -6px #000a;
  }

  .arrastrando { outline: 4px dashed var(--texto); outline-offset: -12px; }

  .botonera {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(158px, 1fr));
    gap: 16px;
  }

  .cargando { align-self: center; padding: 14px; }

  .centro {
    position: absolute;
    inset: 0;
    display: grid;
    gap: 14px;
    place-content: center;
    justify-items: center;
    padding: 22px;
    text-align: center;
    pointer-events: none;
  }

  .centro button { pointer-events: auto; }

  .grande { font: 800 44px/1 var(--condensada); }

  footer { flex-wrap: wrap; gap: 14px 24px; }

  footer label { flex: 1 1 130px; min-width: 0; }

  .guardar { display: flex; gap: 9px; align-items: center; padding-block: 12px; }

  .mensaje {
    padding: 10px 22px;
    font-weight: 600;
    color: var(--tinta);
    background: var(--texto);
  }

  .cortar {
    padding: 14px 22px;
    font: 800 21px/1 var(--condensada);
    color: var(--tinta);
    background: var(--texto);
    border: 0;
    border-radius: 10px;
    box-shadow: 0 6px 0 #958b7d;
    transition: transform 70ms ease-out, box-shadow 70ms ease-out;
  }

  .cortar:active { transform: translateY(5px); box-shadow: 0 1px 0 #958b7d; }

  @media (max-width: 620px) {
    header, nav, footer { padding-inline: 14px; }
    header { flex-wrap: wrap; }
    main { padding: 14px; }
  }
</style>
