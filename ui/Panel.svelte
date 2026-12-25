<script lang="ts" module>
  import type { NombreIcono } from "./Icono.svelte";

  export interface Seccion {
    id: string;
    nombre: string;
    icono?: string | null;
    /** Si no hay imagen; sin ninguno de los dos van las iniciales. */
    dibujo?: NombreIcono;
  }
</script>

<script lang="ts" generics="S extends Seccion">
  import type { Snippet } from "svelte";
  import Icono from "./Icono.svelte";

  interface Props {
    /** Una sección por icono de la columna, en el mismo orden. */
    secciones: S[];
    etiqueta: string;
    barra: Snippet;
    contenido: Snippet<[S]>;
    /** Botones junto al título de cada sección. */
    herramientas?: Snippet<[S]>;
    /** Al final de la columna de iconos. */
    fin?: Snippet;
    vacio?: Snippet;
    pie: Snippet;
    alMenu?: (s: S) => void;
  }
  const { secciones, etiqueta, barra, contenido, herramientas, fin, vacio, pie, alMenu }: Props = $props();

  let lista: HTMLElement;
  let visible = $state("");

  const seccion = (id: string) => lista.querySelector<HTMLElement>(`[data-seccion="${CSS.escape(id)}"]`);

  /** La sección que está arriba manda; al llegar al fondo, la última. */
  function mirar() {
    const todas = [...lista.querySelectorAll<HTMLElement>("[data-seccion]")];
    const fondo = lista.scrollTop > 0 && lista.scrollTop + lista.clientHeight >= lista.scrollHeight - 2;
    const actual = fondo ? todas.at(-1) : todas.findLast((s) => s.offsetTop <= lista.scrollTop + 24);
    visible = (actual ?? todas[0])?.dataset.seccion ?? "";
  }

  $effect(() => {
    void secciones;
    mirar();
  });

  function ir(id: string) {
    const s = seccion(id);
    if (!s) return;
    s.querySelector("details")!.open = true;
    lista.scrollTop = s.offsetTop - 4;
    mirar();
    visible = id;
  }

  const iniciales = (n: string) => n.split(/\s+/).map((p) => [...p][0]).join("").slice(0, 3).toUpperCase();
</script>

<div class="panel">
  <div class="barra">{@render barra()}</div>
  <nav class="riel" aria-label={etiqueta}>
    {#each secciones as s (s.id)}
      <button class="lugar" aria-current={visible === s.id} aria-label={s.nombre} title={s.nombre}
        onclick={() => ir(s.id)} oncontextmenu={() => alMenu?.(s)}>
        {#if s.icono}
          <img src={s.icono} alt="" loading="lazy" draggable="false" />
        {:else if s.dibujo}
          <Icono nombre={s.dibujo} lleno={s.dibujo === "estrella"} />
        {:else}
          {iniciales(s.nombre)}
        {/if}
      </button>
    {/each}
    {@render fin?.()}
  </nav>
  <div class="lista" bind:this={lista} onscroll={mirar}>
    {#each secciones as s (s.id)}
      <section data-seccion={s.id} aria-label={s.nombre}>
        <details open>
          <summary>{s.nombre}</summary>
          {@render contenido(s)}
        </details>
        {#if herramientas}<div class="herramientas">{@render herramientas(s)}</div>{/if}
      </section>
    {/each}
    {@render vacio?.()}
  </div>
  <div class="pie">{@render pie()}</div>
</div>

<style>
  .panel {
    display: grid;
    flex: 1;
    grid-template: auto minmax(0, 1fr) auto / 64px minmax(0, 1fr);
    min-height: 0;
    background: var(--carcasa);
  }

  .barra {
    display: flex;
    grid-column: 1 / -1;
    gap: 10px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--borde);
  }

  .barra :global(input) { flex: 1; min-width: 100px; }

  .riel {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: center;
    padding: 12px 0;
    overflow-y: auto;
    background: var(--hueco);
    scrollbar-width: none;
  }

  .riel :global(.lugar) {
    position: relative;
    display: grid;
    flex: none;
    place-items: center;
    width: 40px;
    height: 40px;
    padding: 0;
    overflow: hidden;
    font: 700 15px/1 var(--condensada);
    background: var(--ficha);
    border: 0;
    border-radius: var(--radio-lugar);
  }

  .riel :global(.lugar:hover) { background: var(--ficha-viva); }

  .riel .lugar[aria-current="true"] { box-shadow: 0 0 0 2px var(--hueco), 0 0 0 4px var(--texto); }

  .lugar img { width: 100%; height: 100%; object-fit: cover; }

  .lista { position: relative; padding: 4px 16px 16px; overflow-y: auto; }

  section { position: relative; }

  summary {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 14px 80px 8px 0;
    font-weight: 600;
    color: var(--apagado);
    cursor: pointer;
    list-style: none;
  }

  summary:hover { color: var(--texto); }

  summary::after {
    width: 7px;
    height: 7px;
    content: "";
    border: solid currentColor;
    border-width: 0 2px 2px 0;
    transform: rotate(-45deg);
  }

  [open] > summary::after { transform: translateY(-2px) rotate(45deg); }

  .herramientas { position: absolute; top: 8px; right: 0; display: flex; gap: 2px; }

  .herramientas :global(button) {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    padding: 0;
    color: var(--apagado);
    background: none;
    border: 0;
    border-radius: var(--radio);
  }

  .herramientas :global(button:hover) { color: var(--texto); background: var(--ficha); }

  .pie {
    display: flex;
    grid-column: 1 / -1;
    gap: 12px;
    align-items: center;
    min-height: 52px;
    padding: 8px 16px;
    background: var(--hueco);
  }

  /* En una ventana muy baja, primero los sonidos. */
  @media (max-height: 500px) {
    .pie:not(:has(button)) { display: none; }
  }
</style>
