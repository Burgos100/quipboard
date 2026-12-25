<script lang="ts">
  import { untrack } from "svelte";
  import Atajo from "./Atajo.svelte";
  import Efectos from "./Efectos.svelte";
  import Emoji from "./Emoji.svelte";
  import Recorte from "./Recorte.svelte";
  import { COLORES, conEfectos, segundos, suenaMs, type Categoria, type Color, type Sonido } from "./tipos";

  interface Props {
    sonido: Sonido;
    categorias: Categoria[];
    ocupados: string[];
    alGuardar: (cambios: Partial<Sonido>) => void;
    alEliminar: () => void;
    alCerrar: () => void;
  }
  const { sonido, categorias, ocupados, alGuardar, alEliminar, alCerrar }: Props = $props();

  // Copia: cancelar no debe cambiar nada.
  let s = $state(untrack(() => ({ ...sonido })));
  let confirmando = $state(false);
  let recortando = $state(false);
  let conEfecto = $state(false);
  let dialogo: HTMLDialogElement;
  $effect(() => dialogo.showModal());

  function guardar(e: SubmitEvent) {
    e.preventDefault();
    alGuardar(s);
  }
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-editor">
  {#if confirmando}
    <div class="contenido">
      <h2 id="titulo-editor">¿Eliminar «{sonido.nombre}»?</h2>
      <p>El audio irá a la Papelera de reciclaje. El archivo original que soltaste no se toca.</p>
      <div class="acciones">
        <button class="plano" onclick={() => (confirmando = false)}>Volver</button>
        <button class="fuerte" onclick={alEliminar}>Eliminar</button>
      </div>
    </div>
  {:else}
    <form onsubmit={guardar}>
      <h2 id="titulo-editor">Editar sonido</h2>
      <div class="cabeza">
        <label class="campo">
          Nombre
          <input type="text" bind:value={s.nombre} maxlength="60" required />
        </label>
        {#if s.emoji?.startsWith("data:")}
          <div class="campo">
            Emoji
            <button type="button" class="plano imagen" onclick={() => (s.emoji = null)}>
              <Emoji emoji={s.emoji} nombre={s.nombre} />Quitar
            </button>
          </div>
        {:else}
          <label class="campo">
            Emoji
            <input type="text" bind:value={s.emoji} maxlength="16" placeholder="Win + ." />
          </label>
        {/if}
      </div>
      <fieldset>
        <legend>Color</legend>
        {#each Object.entries(COLORES) as [id, nombre] (id)}
          <label class="color" data-color={id} title={nombre}>
            <input type="radio" name="color" value={id as Color} bind:group={s.color} aria-label={nombre} />
          </label>
        {/each}
      </fieldset>
      <div class="par">
        <label class="campo">
          Categoría
          <select bind:value={s.categoria}>
            <option value={null}>Ninguna</option>
            {#each categorias as c (c.id)}<option value={c.id}>{c.nombre}</option>{/each}
          </select>
        </label>
        <Atajo etiqueta="Atajo" clave={s.id} atajo={s.atajo} alCambiar={(a) => (s.atajo = a)}
          ocupado={!!s.atajo && ocupados.includes(s.atajo)} />
      </div>
      <div class="recorte">
        <span>{s.recorte || conEfectos(s.efectos) ? `Suena ${segundos(suenaMs(s))}; el original dura ${segundos(s.duracion_ms)}` : `Dura ${segundos(s.duracion_ms)}`}</span>
        <button type="button" class="plano" disabled={s.perdido} onclick={() => (recortando = true)}>Recortar…</button>
        <button type="button" class="plano" disabled={s.perdido} onclick={() => (conEfecto = true)}>Efectos…</button>
      </div>
      <label class="campo">
        <span>Volumen propio: {s.volumen_db > 0 ? "+" : ""}{s.volumen_db} dB</span>
        <input type="range" min="-30" max="12" step="1" bind:value={s.volumen_db} />
      </label>
      <label>
        <input type="checkbox" bind:checked={s.normalizar} />
        Emparejar con el volumen de los demás sonidos
      </label>
      <label class="campo">
        Si lo pulsas mientras suena
        <select bind:value={s.al_repetir}>
          <option value="reiniciar">Empieza de nuevo</option>
          <option value="superponer">Suena otra vez encima</option>
          <option value="detener">Se detiene</option>
        </select>
      </label>
      <div class="acciones">
        <button type="button" class="plano aparte" onclick={() => (confirmando = true)}>Eliminar…</button>
        <button type="button" class="plano" onclick={() => dialogo.close()}>Cancelar</button>
        <button class="fuerte">Guardar</button>
      </div>
    </form>
  {/if}
</dialog>

{#if conEfecto}
  <Efectos sonido={s} alElegir={(e) => (s.efectos = e)} alCerrar={() => (conEfecto = false)} />
{/if}

{#if recortando}
  <Recorte sonido={s} alElegir={(r) => (s.recorte = r)} alCerrar={() => (recortando = false)} />
{/if}

<style>
  .recorte { display: flex; gap: 10px; align-items: center; }

  .recorte span { flex: 1; }

  .recorte button { flex: none; }

  .cabeza { display: grid; grid-template-columns: 1fr 110px; gap: 14px; }

  .imagen { display: flex; gap: 8px; align-items: center; justify-content: center; }

  fieldset {
    display: flex;
    gap: 10px;
    padding: 0;
    margin: 0;
    border: 0;
  }

  legend { padding: 0 0 5px; }

  .color {
    position: relative;
    flex: 1;
    height: 34px;
    background: var(--goma);
    border-radius: 6px;
    cursor: pointer;
  }

  .color input { position: absolute; opacity: 0; }

  .color:has(:checked) { box-shadow: 0 0 0 3px var(--carcasa), 0 0 0 6px var(--texto); }

  .color:has(:focus-visible) { outline: 3px solid var(--texto); outline-offset: 7px; }
</style>
