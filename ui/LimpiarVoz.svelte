<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { Ajustes } from "./tipos";

  const { ajustes, alFallar }: { ajustes: Ajustes; alFallar: (e: unknown) => void } = $props();
</script>

<div>
  <label>
    <input type="checkbox" checked={ajustes.limpiar_voz}
      onchange={(e) => invoke("limpiar_voz", { activo: e.currentTarget.checked }).catch(alFallar)} />
    Quitar el ruido de mi micrófono
  </label>
  <p class="nota">Limpia solo tu voz y deja enteros los sonidos. Reemplaza al filtro de ruido de Discord, que debe quedar apagado.</p>
</div>

<style>
  div { display: grid; gap: 4px; }
</style>
