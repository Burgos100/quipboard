<script lang="ts" module>
  const TRAZOS = {
    estrella: "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.9-5.2-2.8-5.2 2.8 1-5.9L3.5 9.7l5.9-.8z",
    altavoz: "M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM15.5 9a4.2 4.2 0 0 1 0 6M18 6.5a7.8 7.8 0 0 1 0 11",
    lapiz: "M4 20l1-4.5L16 4.5 19.5 8 8.5 19z",
    mas: "M12 5v14M5 12h14",
    barras: "M5 20v-6M12 20V4M19 20v-10",
    nota: "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z",
  };
  export type NombreIcono = keyof typeof TRAZOS;
</script>

<script lang="ts">
  const { nombre, lleno = false }: { nombre: NombreIcono; lleno?: boolean } = $props();
</script>

<svg viewBox="0 0 24 24" width="18" height="18" fill={lleno ? "currentColor" : "none"} stroke="currentColor"
  stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={TRAZOS[nombre]} />
</svg>
