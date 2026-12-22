import assert from "node:assert/strict";
import { test } from "node:test";
import { empacar, leerLista } from "./discord.ts";

const ID = "1277487942318686248";

test("lee la lista del plugin", () => {
  const [s, ...resto] = leerLista(JSON.stringify({
    quipboard: 1,
    servidores: [
      {
        id: ID,
        nombre: "𝐀𝐕𝐈𝐒𝐎𝐒  𝟑𝟑",
        icono: "a_0f",
        sonidos: [{ id: ID, nombre: "UNO", emojiId: ID }, { id: "2", nombre: "", emoji: "🦆" }],
      },
      { id: "5", nombre: "Sin sonidos", sonidos: [] },
    ],
  }));
  assert.equal(resto.length, 0);
  assert.equal(s.nombre, "AVISOS 33");
  assert.equal(s.icono, `https://cdn.discordapp.com/icons/${ID}/a_0f.webp?size=64`);
  assert.deepEqual(s.sonidos, [
    { id: ID, nombre: "UNO", emoji: `https://cdn.discordapp.com/emojis/${ID}.webp?size=48` },
    { id: "2", nombre: "Sin nombre", emoji: "🦆" },
  ]);
});

test("acepta el enlace o el número de un sonido", () => {
  for (const p of [ID, ` https://cdn.discordapp.com/soundboard-sounds/${ID}\n`]) {
    assert.equal(leerLista(p)[0].sonidos[0].id, ID);
  }
});

test("descarta lo que no es un número o no viene de la lista", () => {
  const malo = { id: "../x", nombre: "a" };
  const datos = { quipboard: 1, servidores: [{ id: "1", icono: "../../x", sonidos: [malo, { id: "7" }, null] }] };
  const [s] = leerLista(JSON.stringify(datos));
  assert.equal(s.icono, null);
  assert.deepEqual(s.sonidos.map((x) => x.id), ["7"]);
  const enlaceAjeno = `https://ejemplo.com/${ID}`;
  for (const p of ["", "hola", "null", "[]", "{}", enlaceAjeno, '{"quipboard":1,"servidores":[]}']) {
    assert.throws(() => leerLista(p), undefined, p);
  }
});

test("junta los datos y el audio", () => {
  const p = empacar({ n: "ñ" }, new Uint8Array([7, 8]));
  assert.deepEqual([...p.slice(0, 4)], [10, 0, 0, 0]);
  assert.equal(new TextDecoder().decode(p.slice(4, 14)), '{"n":"ñ"}');
  assert.deepEqual([...p.slice(14)], [7, 8]);
});
