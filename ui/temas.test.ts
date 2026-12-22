import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { TEMAS } from "./temas.ts";

const leer = (f: string) => readFileSync(new URL(f, import.meta.url), "utf8");

function variables(css: string, selector: string) {
  const bloque = css.split(`${selector} {`)[1]?.split("}")[0];
  assert.ok(bloque, `falta ${selector}`);
  return Object.fromEntries([...bloque.matchAll(/--([\w-]+):\s*([^;]+);/g)].map(([, k, v]) => [k, v]));
}

function luz(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contraste(a: string, b: string) {
  const [x, y] = [luz(a), luz(b)].sort((m, n) => n - m);
  return (x + 0.05) / (y + 0.05);
}

test("todos los temas se leen bien", () => {
  const base = variables(leer("estilo.css"), ":root, [data-tema]");
  const fallos: string[] = [];
  for (const tema of Object.keys(TEMAS)) {
    const v = tema === "grafito" ? base : { ...base, ...variables(leer("temas.css"), `\n[data-tema="${tema}"]`) };
    const pares: [string, string, number][] = [
      ...["carcasa", "hueco", "ficha", "ficha-viva"].flatMap((f): [string, string, number][] => [
        [v.texto, v[f], 4.5],
        [v.apagado, v[f], 4.5],
      ]),
      [v["sobre-accion"], v.accion, 4.5],
      [v["sobre-accion"], v["accion-viva"], 4.5],
      ["#ffffff", v.elegida, 4.5],
      ["#ffffff", v["elegida-viva"], 4.5],
      [v.tinta, v.fallo, 4.5],
      [v.luz, v.ficha, 3],
      [v.contorno, v.carcasa, 3],
      ...[...v.cabecera.matchAll(/#\w{6}/g)].map(([c]): [string, string, number] => [v["sobre-cabecera"], c, 4.5]),
    ];
    for (const [a, b, minimo] of pares)
      if (contraste(a, b) < minimo) fallos.push(`${tema}: ${a} sobre ${b} = ${contraste(a, b).toFixed(2)}, pide ${minimo}`);
  }
  assert.deepEqual(fallos, []);
});
