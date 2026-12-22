<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { tick } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import Ajustes from "./Ajustes.svelte";
  import { nombreAtajo } from "./atajos.ts";
  import Discord from "./Discord.svelte";
  import Editor from "./Editor.svelte";
  import Ficha from "./Ficha.svelte";
  import Guia, { PASOS } from "./Guia.svelte";
  import Icono from "./Icono.svelte";
  import Medidor from "./Medidor.svelte";
  import Panel, { type Seccion } from "./Panel.svelte";
  import Temas from "./Temas.svelte";
  import { ESTADOS, plano, suenaMs, type Agregado, type Categoria, type Estado, type Sonido, type Vista } from "./tipos";

  let vista: Vista | undefined = $state();
  let estado: Estado = $state("en_vivo");
  let busqueda = $state("");
  let editando: Sonido | undefined = $state();
  let categoriaAbierta: { id: string | null; nombre: string } | undefined = $state();
  let verAjustes = $state(false);
  let verTemas = $state(false);
  let verBandeja = $state(false);
  let verCaptura = $state(false);
  let verGuia = $state(false);
  let verDiscord = $state(false);
  let mirado: Sonido | undefined = $state();
  let nivel = $state(0);
  /** La página no se entera por sí sola de que su ventana está escondida. */
  let visible = true;
  let mensaje = $state("");
  let arrastrando = $state(false);
  /** Categoría bajo el archivo que se está arrastrando. */
  let destino: Categoria | null = $state(null);
  let importando = $state(0);
  let avisos: string[] = $state([]);
  let sonando: Record<string, { turno: number; ms: number }> = $state({});
  let turno = 0;

  /** `categoria` falta en las secciones donde no se puede soltar un audio. */
  type Grupo = Seccion & { sonidos: Sonido[]; categoria?: Categoria };

  const secciones = $derived.by((): Grupo[] => {
    if (!vista?.sonidos.length) return [];
    const { sonidos, categorias } = vista;
    if (busqueda.trim()) {
      const hallados = sonidos.filter((s) => plano(s.nombre).includes(plano(busqueda)));
      return hallados.length ? [{ id: "busqueda", nombre: "Resultados de la búsqueda", sueltos: true, sonidos: hallados }] : [];
    }
    const favoritos = sonidos.filter((s) => s.favorito);
    const sueltos = sonidos.filter((s) => !s.categoria);
    return [
      ...(favoritos.length ? [{ id: "favoritos", nombre: "Favoritos", favoritos: true, sonidos: favoritos }] : []),
      ...categorias.map((c) => ({ ...c, categoria: c, sonidos: sonidos.filter((s) => s.categoria === c.id) })),
      ...(sueltos.length ? [{ id: "sueltos", nombre: "Sin categoría", sueltos: true, sonidos: sueltos }] : []),
    ];
  });

  function duracion(ms: number) {
    const s = ms / 1000;
    if (s < 60) return `${s.toLocaleString("es", { maximumFractionDigits: 1 })} s`;
    return `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  }

  const avisar = (e: unknown) => avisos.includes(String(e)) || avisos.push(String(e));

  async function cargar() {
    vista = await invoke<Vista>("abrir_biblioteca");
  }

  /** Ejecuta un cambio y aplica solo lo que cambió. Si falla, vuelve a leer todo: se ve lo guardado. */
  async function cambiar<T>(orden: string, args: Record<string, unknown>, aplicar?: (r: T, v: Vista) => void) {
    try {
      const r = await invoke<T>(orden, args);
      if (vista) aplicar?.(r, vista);
      return r;
    } catch (e) {
      avisar(e);
      await cargar().catch(avisar);
    }
  }

  /** Reemplaza el que tenga el mismo id o, si es nuevo, lo pone al final. */
  function poner<T extends { id: string }>(lista: T[], x: T) {
    const i = lista.findIndex((y) => y.id === x.id);
    lista[i < 0 ? lista.length : i] = x;
  }

  const editar = (id: string, cambios: Partial<Sonido>) =>
    cambiar<Sonido>("editar_sonido", { id, cambios }, (s, v) => poner(v.sonidos, s));

  function marcar(id: string, ms: number) {
    const mio = ++turno;
    sonando[id] = { turno: mio, ms };
    if (ms) setTimeout(() => sonando[id]?.turno === mio && delete sonando[id], ms);
  }

  async function importar(rutas: string[], categoria: string | null = null) {
    if (!rutas.length) return;
    importando += rutas.length;
    // De a uno, para que los botones aparezcan a medida que están listos.
    for (const ruta of rutas) {
      await cambiar<Sonido>("importar", { ruta, categoria }, (s, v) => poner(v.sonidos, s));
      importando--;
    }
  }

  async function elegirArchivos(categoria: string | null = null) {
    const rutas = await open({
      multiple: true,
      title: "Agregar sonidos",
      filters: [{ name: "Audio", extensions: ["wav", "mp3", "flac", "ogg", "opus", "m4a"] }],
    });
    await importar(rutas ?? [], categoria);
  }

  async function guardarCategoria(e: SubmitEvent) {
    e.preventDefault();
    const { id, nombre } = categoriaAbierta!;
    categoriaAbierta = undefined;
    const aplicar = (c: Categoria, v: Vista) => poner(v.categorias, c);
    if (id) await cambiar("renombrar_categoria", { id, nombre }, aplicar);
    else {
      const nueva = await cambiar("crear_categoria", { nombre }, aplicar);
      await tick();
      document.querySelector(`[data-seccion="${nueva?.id}"]`)?.scrollIntoView();
    }
  }

  function agregado({ sonido, categoria }: Agregado) {
    if (!vista) return;
    if (categoria) poner(vista.categorias, categoria);
    poner(vista.sonidos, sonido);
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

  async function mostrarGuardado(s: Sonido) {
    busqueda = "";
    if (vista) poner(vista.sonidos, s);
    await tick();
    document.querySelector(`[data-sonido="${s.id}"]`)?.scrollIntoView({ block: "center" });
    mensaje = `Guardado: «${s.nombre}»`;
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
  listen<Pick<Vista, "ajustes" | "ocupados">>("cambio", (e) => vista && Object.assign(vista, e.payload));
  listen<string>("aviso", (e) => avisar(e.payload));
  listen<Sonido>("guardado", (e) => mostrarGuardado(e.payload).catch(avisar));
  listen<boolean>("visible", (e) => (visible = e.payload));
  setInterval(async () => {
    if (!visible) return;
    const pico = await invoke<number>("nivel_microfono");
    // De -60 a 0 dB; baja poco a poco para que se pueda leer.
    nivel = Math.max((20 * Math.log10(pico) + 60) / 60, nivel - 0.06, 0);
  }, 80);
  listen("explicar_bandeja", () => (verBandeja = true));
  getCurrentWebview().onDragDropEvent(({ payload: p }) => {
    // Las ventanas abiertas encima no reciben archivos.
    if (document.querySelector("dialog[open]")) return;
    arrastrando = p.type === "enter" || p.type === "over";
    if (p.type === "leave") destino = null;
    if (p.type === "over" || p.type === "drop") {
      const { x, y } = p.position.toLogical(devicePixelRatio);
      const s = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-seccion]");
      destino = vista?.categorias.find((c) => c.id === s?.dataset.seccion) ?? null;
    }
    if (p.type === "drop") {
      importar(p.paths, destino?.id);
      destino = null;
    }
  });
</script>

<div class="carcasa">
  <header>
    <h1>Quipboard</h1>
    <button class={["estado", { vivo: estado === "en_vivo" }]} onclick={() => (verAjustes = true)}>
      <span class="piloto" aria-hidden="true"></span>{ESTADOS[estado].titulo}
    </button>
    <Medidor {nivel} />
    <button class="plano" onclick={() => (verTemas = true)}>Tema</button>
    <button class="plano" onclick={() => (verAjustes = true)}>Ajustes</button>
  </header>

  {#if avisos.length}
    <div class="avisos" role="alert">
      <ul>
        {#each avisos as a, i (i)}<li>{a}</li>{/each}
      </ul>
      <button class="plano" onclick={() => (avisos = [])}>Entendido</button>
    </div>
  {/if}

  {#if vista && !vista.sonidos.length && !importando}
    <main class={["vacia", { arrastrando }]}>
      <p class="grande">{arrastrando ? "Suelta para agregar" : "Suelta aquí tus audios"}</p>
      <p class="nota">WAV, MP3, FLAC, OGG o M4A, de hasta 5 minutos</p>
      <div class="acciones">
        <button class="plano" onclick={() => (verDiscord = true)}>Importar de Discord</button>
        <button class="fuerte" onclick={() => elegirArchivos()}>Elegir archivos</button>
      </div>
    </main>
  {:else}
    <main class={{ arrastrando }}>
      <Panel {secciones} etiqueta="Categorías" alMenu={(s) => s.categoria && editarCategoria(s.categoria)}>
        {#snippet barra()}
          <input type="search" placeholder="Buscar el sonido ideal" aria-label="Buscar sonidos" bind:value={busqueda} />
          <button class="plano" onclick={() => (verDiscord = true)}>Importar de Discord</button>
          <button class="fuerte" onclick={() => elegirArchivos()}>Agregar</button>
        {/snippet}
        {#snippet fin()}
          <button class="lugar" onclick={() => (categoriaAbierta = { id: null, nombre: "" })}
            aria-label="Nueva categoría" title="Nueva categoría"><Icono nombre="mas" /></button>
        {/snippet}
        {#snippet herramientas(g)}
          {const c = $derived(g.categoria)}
          {#if c}
            <button onclick={() => elegirArchivos(c.id)} aria-label="Agregar a {c.nombre}" title="Agregar aquí">
              <Icono nombre="mas" />
            </button>
            <button onclick={() => editarCategoria(c)} aria-label="Cambiar {c.nombre}" title="Cambiar categoría">
              <Icono nombre="lapiz" />
            </button>
          {/if}
        {/snippet}
        {#snippet contenido(g)}
          <div class={["rejilla", { destino: destino && destino.id === g.id }]}>
            {#each g.sonidos as s (s.id)}
              <div class="celda" data-sonido={s.id}>
                <Ficha nombre={s.nombre} emoji={s.emoji} color={s.color} suena={sonando[s.id]} apagada={s.perdido}
                  dato={s.perdido ? "Falta el archivo" : s.atajo ? nombreAtajo(s.atajo) : undefined}
                  alPulsar={() => invoke("sonar", { id: s.id }).catch(avisar)}
                  alMenu={() => (editando = s)} alMirar={() => (mirado = s)}>
                  {#snippet acciones()}
                    <button onclick={() => invoke("oir_para_mi", { id: s.id }).catch(avisar)}
                      aria-label="Escuchar {s.nombre}" title="Escuchar solo tú"><Icono nombre="altavoz" /></button>
                    <button aria-pressed={s.favorito} aria-label="{s.nombre} en favoritos"
                      title={s.favorito ? "Quitar de favoritos" : "Agregar a favoritos"}
                      onclick={() => editar(s.id, { ...s, favorito: !s.favorito })}>
                      <Icono nombre="estrella" lleno={s.favorito} />
                    </button>
                    <button onclick={() => (editando = s)} aria-label="Editar {s.nombre}" title="Editar">
                      <Icono nombre="lapiz" />
                    </button>
                  {/snippet}
                </Ficha>
              </div>
            {:else}
              <p class="nota">Suelta audios aquí para agregarlos.</p>
            {/each}
          </div>
        {/snippet}
        {#snippet vacio()}
          {#if busqueda.trim() && !secciones.length}
            <p class="nota nada">Ningún sonido se llama «{busqueda.trim()}».</p>
          {/if}
        {/snippet}
        {#snippet pie()}
          {const s = $derived(vista?.sonidos.find((x) => x.id === mirado?.id))}
          <p class="mirado" role="status">
            {#if destino}Suelta para agregar a <strong>{destino.nombre}</strong>
            {:else if arrastrando}Suelta para agregar
            {:else if importando}Agregando {importando}…
            {:else if s}
              <strong>{s.nombre}</strong>
              <span class="nota">
                {duracion(suenaMs(s))}{#if s.atajo}, atajo {nombreAtajo(s.atajo)}{vista?.ocupados.includes(s.atajo)
                  ? " (lo está usando otro programa)" : ""}{/if}
              </span>
            {:else}<span class="nota">Pulsa un sonido para que lo oigan todos. El altavoz suena solo para ti.</span>{/if}
          </p>
        {/snippet}
      </Panel>
    </main>
  {/if}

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
    alGuardar={(cambios) => editar(cerrarEditor(), cambios)}
    alEliminar={() => {
      const id = cerrarEditor();
      delete sonando[id];
      cambiar("eliminar_sonido", { id }, (_, v) => (v.sonidos = v.sonidos.filter((s) => s.id !== id)));
    }}
    alCerrar={() => (editando = undefined)}
  />
{/if}

{#if verDiscord && vista}
  <Discord sonidos={vista.sonidos} alAgregar={agregado} alCerrar={() => (verDiscord = false)} />
{/if}

{#if verAjustes && vista}
  <Ajustes ajustes={vista.ajustes} ocupados={vista.ocupados} {estado} {nivel} alCapturar={capturar}
    alRepetirGuia={() => {
      verAjustes = false;
      verGuia = true;
    }}
    alFallar={avisar} alCerrar={() => (verAjustes = false)} />
{/if}

{#if verTemas}<Temas alCerrar={() => (verTemas = false)} />{/if}

{#if categoriaAbierta}
  {const c = $derived(categoriaAbierta)}
  <dialog {@attach modal} onclose={() => (categoriaAbierta = undefined)} aria-labelledby="titulo-categoria">
    <form onsubmit={guardarCategoria}>
      <h2 id="titulo-categoria">{c.id ? "Cambiar categoría" : "Nueva categoría"}</h2>
      <label class="campo">
        Nombre
        <input type="text" bind:value={c.nombre} maxlength="60" required />
      </label>
      {#if c.id}<p class="nota">Si la eliminas, sus sonidos se conservan sin categoría.</p>{/if}
      <div class="acciones">
        {#if c.id}
          <button type="button" class="plano aparte" onclick={() => {
            const { id } = c;
            categoriaAbierta = undefined;
            cambiar("eliminar_categoria", { id }, (_, v) => {
              v.categorias = v.categorias.filter((x) => x.id !== id);
              for (const s of v.sonidos) if (s.categoria === id) s.categoria = null;
            });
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

  header, footer {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 12px 16px;
  }

  header {
    --texto: var(--sobre-cabecera);
    color: var(--texto);
    background: var(--cabecera);
  }

  h1 {
    margin: 0 auto 0 0;
    font: 800 26px/1 var(--condensada);
  }

  .estado {
    display: flex;
    gap: 9px;
    align-items: center;
    padding: 7px 12px;
    font-weight: 600;
    background: none;
    border: 0;
    border-radius: var(--radio);
  }

  .estado:hover { background: var(--velo); }

  .avisos {
    display: flex;
    gap: 16px;
    align-items: start;
    max-height: 30vh;
    padding: 12px 22px;
    overflow: auto;
    color: var(--tinta);
    background: var(--fallo);
  }

  .avisos ul { flex: 1; padding: 0; margin: 6px 0; list-style: none; user-select: text; }

  .avisos button { border-color: var(--tinta); }

  main { display: flex; flex: 1; min-height: 0; border-top: 1px solid var(--borde); }

  .vacia { flex-direction: column; gap: 14px; align-items: center; justify-content: center; background: var(--hueco); }

  .arrastrando { outline: 3px dashed var(--texto); outline-offset: -6px; }

  .destino { outline: 2px solid var(--texto); outline-offset: 4px; border-radius: 6px; }

  .celda { min-width: 0; }

  .mirado { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .nada { padding: 24px 0; text-align: center; }

  .grande { font: 800 44px/1 var(--condensada); }

  footer { flex-wrap: wrap; gap: 14px 24px; }

  footer label { flex: 1 1 130px; min-width: 0; }

  .guardar { display: flex; gap: 9px; align-items: center; padding-block: 12px; }

  .mensaje {
    padding: 10px 22px;
    font-weight: 600;
    color: var(--sobre-accion);
    background: var(--accion);
  }

  .cortar { padding: 12px 20px; font-weight: 600; color: var(--sobre-accion); background: var(--accion); border: 0; border-radius: var(--radio); }

  .cortar:hover { background: var(--accion-viva); }

  .cortar:active { transform: translateY(1px); }

  @media (max-width: 620px) {
    header, footer { padding-inline: 14px; }
    header { flex-wrap: wrap; }
    header > :global([role="meter"]) { flex: 1 1 30px; }
  }
</style>
