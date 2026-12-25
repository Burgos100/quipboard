import assert from "node:assert/strict";
import { test } from "node:test";
import { agrupar, masUsados } from "./secciones.ts";
import { suenaMs, type Sonido } from "./tipos.ts";

const sonido = (id: string, cambios: Partial<Sonido> = {}) =>
  ({ id, nombre: id, categoria: null, favorito: false, perdido: false, usos: 0, ...cambios }) as Sonido;

test("los más usados: ocho como máximo, sin los que nunca sonaron ni los perdidos", () => {
  const s = [sonido("nunca"), sonido("perdido", { usos: 99, perdido: true }),
    ...Array.from({ length: 10 }, (_, i) => sonido(`s${i}`, { usos: i + 1 }))];
  assert.deepEqual(masUsados(s), ["s9", "s8", "s7", "s6", "s5", "s4", "s3", "s2"]);
  assert.deepEqual(masUsados([sonido("nunca")]), []);
});

test("las secciones salen en orden y las vacías no salen", () => {
  const s = [sonido("Uno", { favorito: true }), sonido("Dós", { categoria: "c" })];
  const c = [{ id: "c", nombre: "Memes", icono: null }];
  const ids = (usados: string[], busqueda = "") => agrupar(s, c, usados, busqueda).map((g) => g.id);
  assert.deepEqual(ids([]), ["favoritos", "c", "sueltos"]);
  // Uno ya eliminado puede seguir en la lista de usados.
  assert.deepEqual(ids(["Dós", "eliminado"]), ["favoritos", "usados", "c", "sueltos"]);
  assert.deepEqual(agrupar(s, c, [], " dos ")[0].sonidos, [s[1]]);
  assert.deepEqual(ids([], "nada"), []);
});

test("lo que dura un sonido cuenta el recorte y los efectos", () => {
  const efectos = { tono: 5, velocidad: 2, eco: true, saturar: false };
  assert.equal(suenaMs(sonido("x", { duracion_ms: 9000, recorte: [1000, 3000], efectos })), 1000 + 1250);
});
