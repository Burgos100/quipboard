// Atajos en el formato que entiende la app («Control+Alt+Numpad1») y su lectura del teclado.

type Tecla = Pick<
  KeyboardEvent,
  "key" | "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey" | "getModifierState"
>;

const MOVER = /^(Home|End|PageUp|PageDown|Arrow(Up|Down|Left|Right))$/;
const SOLAS = /^(F([1-9]|1\d|2[0-4])|Insert|Pause|ScrollLock|Numpad(\d|Add|Subtract|Multiply|Divide|Decimal))$/;

/** `null` mientras solo hay teclas como Ctrl o Alt. Un atajo global le quita la tecla a todo el PC. */
export function leerTecla(e: Tecla): { atajo: string } | { error: string } | null {
  if (["Control", "Shift", "Alt", "AltGraph", "Meta"].includes(e.key)) return null;
  if (e.metaKey) return { error: "La tecla Windows está reservada para el sistema." };
  if (e.code === "F12") return { error: "Windows reserva F12. Prueba con otra." };

  const altGr = e.getModifierState("AltGraph");
  const ctrl = e.ctrlKey || altGr;
  const alt = e.altKey || altGr;
  if (ctrl && alt && e.key.length === 1 && !e.code.startsWith("Numpad") && !/^[a-z\d]$/i.test(e.key))
    return { error: `Esa combinación escribe «${e.key}» en tu teclado. Prueba con otra.` };

  // La letra se toma de lo que escribe la tecla, no de su posición: así vale en cualquier teclado.
  const tecla = /^[a-z]$/i.test(e.key) ? `Key${e.key.toUpperCase()}` : e.code;
  if (tecla.startsWith("Numpad") && tecla !== "NumpadEnter" && e.key.length > 1)
    return { error: "Activa Bloq Num y no uses Mayús con el teclado numérico." };
  if (!SOLAS.test(tecla)) {
    if (!/^(Key[A-Z]|Digit\d)$/.test(tecla) && !MOVER.test(tecla))
      return { error: "Esa tecla no se puede usar. Prueba con una letra, un número o F1 a F11." };
    if (!ctrl && !alt) return { error: "Sola dejaría de servirte para escribir. Añade Ctrl o Alt." };
  }

  const atajo = [ctrl && "Control", alt && "Alt", e.shiftKey && "Shift", tecla].filter(Boolean).join("+");
  if (/^(Control\+Key[ACSVXZ]|Alt\+F4)$/.test(atajo))
    return { error: "Esa combinación ya la usa Windows para copiar, pegar, guardar o cerrar." };
  return { atajo };
}

const NOMBRES: Record<string, string> = {
  Control: "Ctrl",
  Shift: "Mayús",
  Add: "+",
  Subtract: "-",
  Multiply: "*",
  Divide: "/",
  Decimal: ".",
  Insert: "Insert",
  Pause: "Pausa",
  ScrollLock: "Bloq Despl",
  Home: "Inicio",
  End: "Fin",
  PageUp: "Re Pág",
  PageDown: "Av Pág",
  ArrowUp: "↑",
  ArrowDown: "↓",
  ArrowLeft: "←",
  ArrowRight: "→",
};

export const nombreAtajo = (atajo: string) =>
  atajo
    .split("+")
    .map((t) => {
      const num = t.match(/^Numpad(.+)/)?.[1];
      return num ? `Num ${NOMBRES[num] ?? num}` : (NOMBRES[t] ?? t.replace(/^(Key|Digit)/, ""));
    })
    .join(" + ");
