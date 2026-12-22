<script lang="ts">
  import { ponerTema, TEMAS, temaGuardado, type Tema } from "./temas.ts";

  const { alCerrar }: { alCerrar: () => void } = $props();

  let dialogo: HTMLDialogElement;
  let tema = $state(temaGuardado());

  $effect(() => {
    dialogo.showModal();
    dialogo.querySelector<HTMLElement>(":checked")?.focus();
  });
  $effect(() => ponerTema(tema));
</script>

<dialog bind:this={dialogo} onclose={alCerrar} aria-labelledby="titulo-temas">
  <div class="contenido">
    <h2 id="titulo-temas">Tema</h2>
    <div class="temas" role="radiogroup" aria-labelledby="titulo-temas">
      {#each Object.entries(TEMAS) as [id, nombre] (id)}
        <!-- `data-tema` pinta cada muestra con los colores reales de su tema. -->
        <label data-tema={id}>
          <input type="radio" name="tema" value={id as Tema} bind:group={tema} />
          <span class="franja" aria-hidden="true"></span>
          <span class="fichas" aria-hidden="true"><i></i><i class="suena"></i><i></i><i class="accion"></i></span>
          <span class="nombre">{nombre}</span>
        </label>
      {/each}
    </div>
    <div class="acciones"><button class="fuerte" onclick={() => dialogo.close()}>Listo</button></div>
  </div>
</dialog>

<style>
  /* Sin oscurecer lo de atrás: el cambio se ve en la ventana entera. */
  dialog::backdrop { background: none; }

  .temas {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(120px, 1fr));
    gap: 14px;
    padding: 5px;
  }

  label {
    position: relative;
    display: grid;
    overflow: hidden;
    font-family: var(--fuente);
    color: var(--texto);
    background: var(--carcasa);
    border-radius: var(--radio-ficha);
    box-shadow: 0 0 0 1px var(--contorno);
    cursor: pointer;
  }

  /* El contorno usa el color del tema puesto, no el de la muestra. */
  label:has(:checked) { outline: 3px solid var(--marca); outline-offset: 2px; }

  label:has(:focus-visible) { outline: 3px dashed var(--marca); outline-offset: 2px; }

  dialog { --marca: var(--texto); }

  input { position: absolute; opacity: 0; }

  .franja { height: 12px; background: var(--cabecera); border-bottom: 1px solid var(--borde); }

  .fichas { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; padding: 9px 9px 2px; }

  i { height: 13px; background: var(--ficha); border-radius: calc(var(--radio-ficha) / 2); box-shadow: 0 0 0 1px var(--borde); }

  .suena { box-shadow: inset 0 0 0 2px var(--luz); }

  .accion { background: var(--accion); }

  .nombre { padding: 4px 9px 8px; font-size: 14px; font-weight: 600; }
</style>
