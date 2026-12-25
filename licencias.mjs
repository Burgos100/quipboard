// Junta los textos de licencia de todo lo que va dentro de la app en src-tauri/licencias.txt.
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const meta = JSON.parse(
  execFileSync(
    "cargo",
    ["metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"],
    { maxBuffer: 1 << 28 },
  ),
);
const usados = new Set(meta.resolve.nodes.map((n) => n.id));
const partes = meta.packages
  .filter((p) => p.source && usados.has(p.id))
  .map((p) => ({ nombre: `${p.name} ${p.version}`, licencia: p.license, web: p.repository, carpeta: dirname(p.manifest_path) }));
for (const n of ["svelte", "@tauri-apps/api", "@tauri-apps/plugin-dialog", "@fontsource/barlow", "@fontsource/barlow-condensed", "@fontsource/jersey-10", "uqr"]) {
  const p = JSON.parse(readFileSync(`node_modules/${n}/package.json`, "utf8"));
  partes.push({ nombre: `${n} ${p.version}`, licencia: p.license, web: p.repository?.url, carpeta: `node_modules/${n}` });
}

const textos = new Map();
for (const p of partes) {
  const archivos = readdirSync(p.carpeta).filter((f) => /^(licen[cs]e|copying|copyright|notice|unlicense)/i.test(f));
  for (const f of archivos) {
    let texto;
    try {
      texto = readFileSync(join(p.carpeta, f), "utf8").replace(/\r\n/g, "\n").trim();
    } catch {
      continue; // una carpeta «licenses»
    }
    textos.set(texto, [...(textos.get(texto) ?? []), p.nombre]);
  }
}

const lista = partes.map((p) => `${p.nombre} | ${p.licencia ?? "ver texto"} | ${p.web ?? ""}`).sort();
writeFileSync(
  "src-tauri/licencias.txt",
  `Quipboard usa estos programas de terceros. El código de cada uno está en la dirección indicada.\n\n${lista.join("\n")}\n` +
    [...textos].map(([texto, quienes]) => `\n${"=".repeat(78)}\n${quienes.sort().join(", ")}\n\n${texto}\n`).join(""),
);
console.log(`${partes.length} componentes, ${textos.size} textos`);
