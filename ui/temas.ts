/** Cada uno tiene su bloque en temas.css, salvo Grafito, que está en estilo.css. */
export const TEMAS = {
  grafito: "Grafito",
  medianoche: "Medianoche",
  cyberpunk: "Cyberpunk",
  neon: "Neón",
  atardecer: "Atardecer",
  terminal: "Terminal",
  portatil: "Consola portátil",
  noventas: "Noventas",
  comic: "Cómic",
} as const;

export type Tema = keyof typeof TEMAS;

const GUARDADO = "tema";

export function temaGuardado(): Tema {
  const t = localStorage.getItem(GUARDADO);
  return t && Object.hasOwn(TEMAS, t) ? (t as Tema) : "grafito";
}

export function ponerTema(t: Tema) {
  document.documentElement.dataset.tema = t;
  localStorage.setItem(GUARDADO, t);
}
