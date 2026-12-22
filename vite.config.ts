import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  root: "ui",
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5199, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true, target: "chrome120" },
});
