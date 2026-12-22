import "@fontsource/barlow/latin-400.css";
import "@fontsource/barlow/latin-600.css";
import "@fontsource/barlow-condensed/latin-700.css";
import "@fontsource/barlow-condensed/latin-800.css";
import "@fontsource/jersey-10/latin-400.css";
import "./estilo.css";
import "./temas.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { ponerTema, temaGuardado } from "./temas.ts";

ponerTema(temaGuardado());

// El menú del navegador no pinta nada en la app; en los campos de texto sí sirve.
addEventListener("contextmenu", (e) => {
  if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
});

mount(App, { target: document.body });
