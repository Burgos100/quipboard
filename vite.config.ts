import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  root: "ui",
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5199, strictPort: true },
  build: { outDir: "../dist", emptyOutDir: true, target: ["chrome120", "safari16"], rolldownOptions: { input: ["ui/index.html", "ui/celular.html"] } },
});
