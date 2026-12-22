// Crea el instalador. El compilador deja rutas de esta carpeta de usuario dentro del programa;
// aquí se borran, porque el instalador es para compartirlo.
import { execFileSync, execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import "./licencias.mjs";

// VB-CABLE viaja entero y sin cambios, como piden sus condiciones: https://vb-audio.com/Services/licensing.htm
// Si VB-Audio publica otro paquete, revísalo antes de cambiar estas dos líneas.
const CABLE = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip";
const SHA256 = "bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90";
/** Firma las actualizaciones. Solo la tiene quien publica; sin ella el instalador se crea igual. */
const CLAVE = `${homedir()}/.tauri/quipboard.key`;

const carpeta = "src-tauri/vbcable";
const zip = "target/vbcable.zip";
mkdirSync("target", { recursive: true });
if (!existsSync(zip)) {
  const r = await fetch(CABLE);
  if (!r.ok) throw new Error(`VB-Audio respondió ${r.status}`);
  writeFileSync(zip, new Uint8Array(await r.arrayBuffer()));
}
if (createHash("sha256").update(readFileSync(zip)).digest("hex") !== SHA256) {
  throw new Error(`${zip} no es el paquete de VB-CABLE revisado. Bórralo y prueba otra vez.`);
}
mkdirSync(carpeta, { recursive: true });
// El tar de Windows también abre zip; el de Git no.
execFileSync(`${process.env.SystemRoot}/System32/tar.exe`, ["-xf", zip, "-C", carpeta]);

const firmar = existsSync(CLAVE);
const ajustes = "target/instalador.conf.json";
writeFileSync(ajustes, JSON.stringify({
  bundle: { resources: { "vbcable/": "vbcable/" }, createUpdaterArtifacts: firmar },
}));
execSync(`npx tauri build --config ${ajustes}`, {
  stdio: "inherit",
  env: {
    ...process.env,
    CARGO_ENCODED_RUSTFLAGS: `--remap-path-prefix=${homedir()}=~`,
    ...(firmar && { TAURI_SIGNING_PRIVATE_KEY: readFileSync(CLAVE, "utf8"), TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "" }),
  },
});

const { version } = JSON.parse(readFileSync("package.json", "utf8"));
const nombre = `Quipboard_${version}_x64-setup.exe`;
const hecho = `target/release/bundle/nsis/${nombre}`;
mkdirSync("instalador", { recursive: true });
copyFileSync(hecho, `instalador/${nombre}`);
if (firmar) {
  // Al publicar la versión, y solo entonces, se copia a la raíz: es lo que mira la app instalada.
  writeFileSync("instalador/actualizacion.json", JSON.stringify({
    version,
    platforms: {
      "windows-x86_64": {
        signature: readFileSync(`${hecho}.sig`, "utf8"),
        url: `https://github.com/Burgos100/quipboard/releases/download/v${version}/${nombre}`,
      },
    },
  }, null, 2) + "\n");
}
