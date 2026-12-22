// La lista que copia el plugin de Vencord y la descarga de sus audios. Los datos vienen de fuera:
// solo se aceptan números, y las direcciones se arman aquí.

export interface SonidoDiscord {
  id: string;
  nombre: string;
  /** Emoji común o dirección de su imagen. */
  emoji: string | null;
}

export interface Servidor {
  id: string;
  nombre: string;
  icono: string | null;
  sonidos: SonidoDiscord[];
}

const CDN = "https://cdn.discordapp.com";
const NUMERO = /^\d{1,20}$/;
/** Discord no admite sonidos de más de 512 KB. */
const MAXIMO = 1024 * 1024;

const numero = (x: unknown) => (typeof x === "string" && NUMERO.test(x) ? x : null);

/** Las letras decoradas pasan a normales, para poder leerlas y buscarlas. */
const texto = (x: unknown) => (typeof x === "string" ? x.normalize("NFKC").replace(/\s+/g, " ").trim().slice(0, 60) : "");

const lista = (x: unknown): Record<string, unknown>[] =>
  Array.isArray(x) ? x.filter((e) => e && typeof e === "object") : [];

function leerSonido(s: Record<string, unknown>): SonidoDiscord[] {
  const id = numero(s.id);
  if (!id) return [];
  const propio = numero(s.emojiId);
  const emoji = propio ? `${CDN}/emojis/${propio}.webp?size=48` : typeof s.emoji === "string" ? s.emoji.slice(0, 12) : null;
  return [{ id, nombre: texto(s.nombre) || "Sin nombre", emoji: emoji || null }];
}

/** Acepta la lista del plugin, o el enlace o número de un solo sonido. */
export function leerLista(pegado: string): Servidor[] {
  const uno = pegado.trim().match(/^(?:https:\/\/cdn\.discordapp\.com\/soundboard-sounds\/)?(\d{17,20})$/);
  if (uno) {
    const sonidos = [{ id: uno[1], nombre: `Sonido ${uno[1].slice(-4)}`, emoji: null }];
    return [{ id: "0", nombre: "Discord", icono: null, sonidos }];
  }
  let datos: Record<string, unknown> | null = null;
  try {
    datos = JSON.parse(pegado);
  } catch {
    // Se explica abajo, igual que cualquier otro texto ajeno.
  }
  if (datos?.quipboard !== 1) throw "Eso no es una lista de sonidos. Cópiala desde Discord y vuelve a pegarla.";
  const servidores = lista(datos.servidores).flatMap((s): Servidor[] => {
    const id = numero(s.id);
    const sonidos = lista(s.sonidos).flatMap(leerSonido);
    if (!id || !sonidos.length) return [];
    const icono = typeof s.icono === "string" && /^\w{1,64}$/.test(s.icono) ? s.icono : null;
    return [{
      id,
      nombre: texto(s.nombre) || "Servidor",
      icono: icono && `${CDN}/icons/${id}/${icono}.webp?size=64`,
      sonidos,
    }];
  });
  if (!servidores.length) throw "La lista está vacía: tus servidores no tienen sonidos.";
  return servidores;
}

export async function bajar(id: string): Promise<Uint8Array> {
  const r = await fetch(`${CDN}/soundboard-sounds/${id}`).catch(() => {
    throw "No se pudo conectar con Discord. Revisa tu internet.";
  });
  if (r.status === 404) throw "Ese sonido ya no existe en Discord.";
  if (!r.ok) throw `Discord no entregó el audio (error ${r.status}). Prueba más tarde.`;
  const datos = new Uint8Array(await r.arrayBuffer());
  if (datos.length > MAXIMO) throw "El audio es demasiado grande.";
  return datos;
}

/** Junta los datos y el audio en un solo envío: `[largo del JSON en 4 bytes][JSON][audio]`. */
export function empacar(datos: unknown, audio: Uint8Array): Uint8Array {
  const json = new TextEncoder().encode(JSON.stringify(datos));
  const todo = new Uint8Array(4 + json.length + audio.length);
  new DataView(todo.buffer).setUint32(0, json.length, true);
  todo.set(json, 4);
  todo.set(audio, 4 + json.length);
  return todo;
}

/** Guarda la imagen dentro de la biblioteca: así Quipboard no necesita internet para mostrarla. */
export async function incluir(emoji: string | null): Promise<string | null> {
  if (!emoji?.startsWith("https:")) return emoji;
  try {
    const r = await fetch(emoji);
    if (!r.ok) return null;
    const imagen = await r.blob();
    return await new Promise((bien) => {
      const l = new FileReader();
      l.onload = () => bien(l.result as string);
      l.onerror = () => bien(null);
      l.readAsDataURL(imagen);
    });
  } catch {
    // Sin imagen, el sonido muestra su inicial.
    return null;
  }
}
