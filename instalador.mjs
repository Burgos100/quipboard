// Crea el instalador. El compilador deja rutas de esta carpeta de usuario dentro del programa;
// aquí se borran, porque el instalador es para compartirlo.
import { execSync } from "node:child_process";
import { homedir } from "node:os";
import "./licencias.mjs";

execSync("npx tauri build", {
  stdio: "inherit",
  env: { ...process.env, CARGO_ENCODED_RUSTFLAGS: `--remap-path-prefix=${homedir()}=~` },
});
