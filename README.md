# Metebulla

Botonera de sonidos para Windows 11. Pulsas un botón y el sonido se oye en tus audífonos y en el chat de voz, mezclado con tu micrófono.

> **En desarrollo.** Ya funciona la ventana con sus botones. Faltan los atajos dentro del juego, el asistente de instalación y «guardar lo último que sonó». El plan completo está en [PLAN.md](PLAN.md).

![Ventana de Metebulla con botones de colores, uno sonando](docs/botonera.png)

## Qué hace

- Suelta audios WAV, MP3, FLAC, OGG o M4A y aparecen como botones.
- Volumen separado para ti y para los demás.
- Empareja el volumen de todos los sonidos y evita los picos que revientan oídos.
- Categorías, buscador y ocho colores.
- Si desconectas el micrófono o los audífonos, se recupera sola.
- Sin cuentas, sin nube y sin telemetría: todo queda en tu PC.

## Cómo usarla

Todavía no hay instalador; hay que compilarla.

1. Instala [VB-CABLE](https://vb-audio.com/Cable/) y reinicia. Es una app gratuita (donationware) de VB-Audio; si te sirve, considera donarles.
2. Instala [Rust](https://rustup.rs), [Node.js](https://nodejs.org) y las [herramientas de C++ de Microsoft](https://v2.tauri.app/start/prerequisites/).
3. En la carpeta del proyecto:

   ```powershell
   npm install
   npm run tauri dev
   ```

4. En Discord o en el juego, elige **CABLE Output** como micrófono.

**Mientras uses CABLE Output, Metebulla debe estar abierta**: tu voz pasa por ella. Al dejar de usarla, vuelve a elegir tu micrófono de siempre.

Si tus amigos te oyen a ti pero no a los sonidos, desactiva la supresión de ruido de Discord.

## Cómo está hecha

| Carpeta | Contenido |
|---|---|
| `crates/motor` | Motor de audio en Rust, independiente de la ventana |
| `src-tauri` | La app: biblioteca, bandeja y órdenes (Tauri 2) |
| `ui` | La ventana (Svelte) |
| `fase0` | Prototipo de consola con el que se midió la viabilidad |

```powershell
npm run build            # revisa los tipos y construye la ventana; va primero
cargo test --workspace   # no necesita dispositivos de audio
```

## Licencia

[MIT](LICENSE). Las tipografías Barlow y Barlow Condensed usan la licencia SIL Open Font 1.1.

No tiene relación con VB-Audio ni con Discord. No hay garantía de que los juegos con anti-cheat acepten este tipo de programas.
