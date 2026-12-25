import "./estilos.ts";
import { mount } from "svelte";
import Mando from "./Mando.svelte";
import { TEMAS, ponerTema, temaGuardado, type Tema } from "./temas.ts";

// El enlace es `#clave.tema`. Se deja en la dirección: es lo que se guarda en la pantalla de inicio.
const [clave = "", tema = ""] = location.hash.slice(1).split(".");
ponerTema(Object.hasOwn(TEMAS, tema) ? (tema as Tema) : temaGuardado());
// Volver a escanear con la página abierta solo cambia el #, y eso no la recarga.
addEventListener("hashchange", () => location.reload());
mount(Mando, { target: document.body, props: { clave } });
