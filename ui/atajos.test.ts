import assert from "node:assert/strict";
import { test } from "node:test";
import { leerTecla, nombreAtajo } from "./atajos.ts";

const pulsar = (code: string, key: string, mods = "") =>
  leerTecla({
    code,
    key,
    ctrlKey: mods.includes("c"),
    altKey: mods.includes("a"),
    shiftKey: mods.includes("s"),
    metaKey: mods.includes("w"),
    getModifierState: (m: string) => m === "AltGraph" && mods.includes("g"),
  });

test("acepta teclas que no se usan para escribir", () => {
  assert.deepEqual(pulsar("Numpad1", "1"), { atajo: "Numpad1" });
  assert.deepEqual(pulsar("NumpadDecimal", ","), { atajo: "NumpadDecimal" });
  assert.deepEqual(pulsar("F13", "F13", "s"), { atajo: "Shift+F13" });
  assert.deepEqual(pulsar("KeyK", "k", "ca"), { atajo: "Control+Alt+KeyK" });
  assert.deepEqual(pulsar("Digit1", "!", "cs"), { atajo: "Control+Shift+Digit1" });
  // En un teclado francés, la tecla de la Q escribe una A.
  assert.deepEqual(pulsar("KeyQ", "a", "a"), { atajo: "Alt+KeyA" });
});

test("espera mientras solo hay modificadores", () => {
  assert.equal(pulsar("ControlLeft", "Control", "c"), null);
});

test("rechaza lo que estropearía el teclado", () => {
  const malas = [
    ["KeyA", "a"], ["KeyA", "A", "s"], ["Digit1", "1"], ["Enter", "Enter"], ["NumpadEnter", "Enter"],
    ["Space", " ", "c"], ["Semicolon", "ñ", "c"], ["F12", "F12"], ["KeyK", "k", "w"], ["KeyC", "c", "c"],
    ["F4", "F4", "a"], ["KeyQ", "@", "g"], ["Digit2", "@", "ca"], ["Numpad1", "End"], ["ArrowUp", "ArrowUp"],
  ];
  for (const [code, key, mods] of malas) {
    const r = pulsar(code, key, mods);
    assert.ok(r && "error" in r, `${mods ?? ""} ${code} ${JSON.stringify(r)}`);
  }
});

test("nombres legibles", () => {
  assert.equal(nombreAtajo("Control+Alt+Numpad1"), "Ctrl + Alt + Num 1");
  assert.equal(nombreAtajo("NumpadAdd"), "Num +");
  assert.equal(nombreAtajo("Shift+KeyK"), "Mayús + K");
});
