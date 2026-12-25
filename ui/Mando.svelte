<script lang="ts">
  import Emoji from "./Emoji.svelte";
  import { agrupar, masUsados } from "./secciones.ts";
  import type { Categoria, Sonido } from "./tipos";

  const { clave }: { clave: string } = $props();

  let sonidos: Sonido[] = $state.raw([]);
  let categorias: Categoria[] = $state.raw([]);
  let listo = $state(false);
  let error = $state("");
  let busqueda = $state("");
  let sonando: Record<string, { turno: number; ms: number }> = $state({});
  let turno = 0;

  const usados = $derived(masUsados(sonidos));
  const secciones = $derived(agrupar(sonidos, categorias, usados, busqueda).filter((g) => g.sonidos.length));

  async function pedir(metodo: "GET" | "POST", ruta: string) {
    let r: Response;
    try {
      r = await fetch(ruta, { method: metodo, headers: { "X-Quipboard": clave }, signal: AbortSignal.timeout(6000) });
    } catch {
      throw "No se encuentra tu PC. Revisa que Quipboard esté abierto y que el celular use el mismo wifi.";
    }
    if (r.status === 401) throw "Este celular no está vinculado. En Quipboard, abre Celular y escanea el código.";
    if (!r.ok) throw await r.text();
    error = "";
    return r;
  }

  const fallar = (e: unknown) => (error = String(e));

  async function cargar() {
    ({ sonidos, categorias } = await (await pedir("GET", "/api/sonidos")).json());
    listo = true;
  }

  async function tocar(id: string) {
    const ms = Number(await (await pedir("POST", `/api/sonar/${id}`)).text());
    const mio = ++turno;
    sonando[id] = { turno: mio, ms };
    setTimeout(() => sonando[id]?.turno === mio && delete sonando[id], ms);
  }

  async function cortar() {
    await pedir("POST", "/api/cortar");
    sonando = {};
  }

  cargar().catch(fallar);
  // Al volver a la página puede haber sonidos nuevos.
  document.addEventListener("visibilitychange", () => document.hidden || cargar().catch(fallar));
</script>

<div class="mando">
  <header>
    <input type="search" placeholder="Buscar un sonido" aria-label="Buscar sonidos" bind:value={busqueda} />
  </header>
  {#if error}
    <div class="error" role="alert">
      <p>{error}</p>
      <button class="plano" onclick={() => cargar().catch(fallar)}>Reintentar</button>
    </div>
  {/if}
  <main>
    {#each secciones as g (g.id)}
      <section aria-label={g.nombre}>
        <h2>{g.nombre}</h2>
        <div class="botones">
          {#each g.sonidos as s (s.id)}
            {const suena = $derived(sonando[s.id])}
            <button class={{ sonando: suena?.ms }} disabled={s.perdido} onclick={() => tocar(s.id).catch(fallar)}>
              <Emoji emoji={s.emoji} nombre={s.nombre} color={s.color} />
              <span>{s.nombre}</span>
              {#if suena?.ms}
                {#key suena.turno}<i style:animation-duration="{suena.ms}ms"></i>{/key}
              {/if}
            </button>
          {/each}
        </div>
      </section>
    {:else}
      {#if listo}<p class="nota nada">{busqueda.trim() ? "Ningún sonido se llama así." : "Agrega sonidos en Quipboard, en tu PC."}</p>{/if}
    {/each}
  </main>
  <footer><button class="fuerte" onclick={() => cortar().catch(fallar)}>Cortar todo</button></footer>
</div>

<style>
  .mando { display: flex; flex-direction: column; height: 100dvh; touch-action: manipulation; -webkit-tap-highlight-color: transparent; }

  header, footer { padding: 10px max(14px, env(safe-area-inset-left)); background: var(--hueco); }

  header { padding-top: max(10px, env(safe-area-inset-top)); }

  footer { padding-bottom: max(10px, env(safe-area-inset-bottom)); }

  /* Con menos de 16 px, el iPhone acerca la página al escribir. */
  header input { font-size: 16px; }

  footer button { width: 100%; padding: 15px; font-size: 18px; }

  main { flex: 1; padding: 0 14px 20px; overflow-y: auto; overscroll-behavior: contain; }

  h2 { padding: 18px 0 8px; font: 600 15px/1.2 var(--fuente); color: var(--apagado); }

  .botones { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 10px; }

  .botones button {
    position: relative;
    display: flex;
    gap: 10px;
    align-items: center;
    min-width: 0;
    min-height: 64px;
    padding: 8px 12px;
    overflow: hidden;
    font-weight: 600;
    line-height: 1.2;
    text-align: left;
    background: var(--ficha);
    border: 0;
    border-radius: var(--radio-ficha);
    box-shadow: var(--sombra-ficha);
  }

  .botones button:active { background: var(--ficha-viva); }

  .botones .sonando { box-shadow: inset 0 0 0 2px var(--luz), var(--halo); }

  .botones span { display: -webkit-box; overflow: hidden; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow-wrap: anywhere; }

  i { position: absolute; inset: auto 0 0; height: 4px; background: var(--luz); transform-origin: left; animation: avanzar linear both; }

  .error { display: flex; gap: 12px; align-items: center; padding: 12px 14px; color: var(--tinta); background: var(--fallo); }

  .error p { flex: 1; }

  .error button { border-color: var(--tinta); }

  .nada { padding: 40px 0; text-align: center; }

  @keyframes avanzar {
    from { transform: scaleX(0); }
  }
</style>
