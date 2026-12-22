// Lo mismo que envía src-tauri/src/main.rs.

export const COLORES = {
  mostaza: "Mostaza",
  teja: "Teja",
  musgo: "Musgo",
  petroleo: "Petróleo",
  ciruela: "Ciruela",
  arena: "Arena",
  coral: "Coral",
  hielo: "Hielo",
} as const;

export type Color = keyof typeof COLORES;
export type Repetir = "reiniciar" | "superponer" | "detener";
export type Estado = "en_vivo" | "sin_cable" | "sin_microfono" | "sin_auriculares" | "error";

export interface Sonido {
  id: string;
  nombre: string;
  color: Color;
  categoria: string | null;
  duracion_ms: number;
  volumen_db: number;
  normalizar: boolean;
  al_repetir: Repetir;
  atajo: string | null;
  /** Un emoji, o una imagen como `data:`. */
  emoji: string | null;
  favorito: boolean;
  /** Su número en Discord, si vino de ahí. */
  discord: string | null;
  /** Desde y hasta dónde suena, en milisegundos. */
  recorte: [number, number] | null;
  perdido: boolean;
}

export interface Categoria {
  id: string;
  nombre: string;
  icono: string | null;
}

export interface Ajustes {
  volumen_mi: number;
  volumen_demas: number;
  microfono: string | null;
  auriculares: string | null;
  captura: boolean;
  atajo_cortar: string | null;
  atajo_guardar: string | null;
  atajo_rueda: string | null;
  /** Paso pendiente de la guía. */
  guia: number;
}

export interface Vista {
  sonidos: Sonido[];
  categorias: Categoria[];
  ajustes: Ajustes;
  aviso: string | null;
  /** Atajos asignados que otro programa tiene tomados. */
  ocupados: string[];
}

export const suenaMs = (s: Sonido) => (s.recorte ? s.recorte[1] - s.recorte[0] : s.duracion_ms);

export const segundos = (ms: number) =>
  `${(ms / 1000).toLocaleString("es", { minimumFractionDigits: 2, maximumFractionDigits: 2 })} s`;

/** Para buscar sin que importen tildes ni mayúsculas. */
export const plano = (t: string) => t.normalize("NFKD").replace(/\p{M}/gu, "").trim().toLowerCase();

export interface Dispositivo {
  id: string;
  nombre: string;
}

export interface Agregado {
  sonido: Sonido;
  categoria: Categoria | null;
}

export const ESTADOS: Record<Estado, { titulo: string; ayuda: string }> = {
  en_vivo: {
    titulo: "En vivo",
    ayuda: "Tu voz y tus sonidos están saliendo. En Discord o en el juego, elige «CABLE Output» como micrófono.",
  },
  sin_cable: {
    titulo: "Sin cable",
    ayuda: "Solo tú oyes los sonidos. Para que los oigan los demás, pulsa «Repetir la guía» e instala VB-CABLE; después, reinicia el PC.",
  },
  sin_microfono: {
    titulo: "Sin micrófono",
    ayuda: "Los demás oyen tus sonidos, pero no tu voz. Conecta tu micrófono o elige otro aquí abajo.",
  },
  sin_auriculares: {
    titulo: "Sin audífonos",
    ayuda: "Los demás te oyen, pero tú no oyes los sonidos. Conecta tus audífonos o elige otra salida aquí abajo.",
  },
  error: {
    titulo: "Reconectando",
    ayuda: "Windows no deja usar un dispositivo de audio. Quipboard lo sigue intentando; si no vuelve, reconéctalo.",
  },
};
