<script lang="ts">
  import type { Color } from "./tipos";

  /** `emoji` es un emoji o la dirección de una imagen. Sin él, la inicial sobre su color. */
  const { emoji, nombre, color }: { emoji: string | null; nombre: string; color?: Color } = $props();
  const imagen = $derived(!!emoji && /^(data|https):/.test(emoji));
</script>

{#if imagen}
  <img src={emoji} alt="" loading="lazy" draggable="false" />
{:else if emoji}
  <span class="emoji" aria-hidden="true">{emoji}</span>
{:else}
  <span class="inicial" data-color={color} aria-hidden="true">{[...nombre][0]?.toUpperCase()}</span>
{/if}

<style>
  img, .emoji, .inicial { flex: none; width: 22px; height: 22px; }

  img { object-fit: contain; border-radius: 4px; }

  .emoji { font: 18px/22px "Segoe UI Emoji", sans-serif; text-align: center; }

  .inicial {
    font: 800 15px/22px var(--condensada);
    color: var(--rotulo, var(--texto));
    text-align: center;
    background: var(--goma, var(--borde));
    border-radius: 6px;
  }
</style>
