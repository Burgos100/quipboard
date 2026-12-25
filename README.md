# Quipboard

Botonera de sonidos para Windows 11. El nombre junta *quip* (ocurrencia) y *clipboard* (portapapeles). Pulsas un botón y el sonido se oye en tus audífonos y en el chat de voz, mezclado con tu micrófono.

> **En desarrollo.** Ya funcionan los botones, los atajos y «guardar lo último». Falta probarla más tiempo y en más juegos. El plan completo está en [PLAN.md](PLAN.md).

![Ventana de Quipboard con los sonidos agrupados por categoría, uno sonando](docs/botonera.png)

## Qué hace

- Suelta audios WAV, MP3, FLAC, OGG (Vorbis u Opus) o M4A sobre una categoría y quedan en ella.
- Escucha un sonido solo tú antes de que lo oigan los demás.
- Importa los sonidos de tus servidores de Discord, sin Nitro. Tú eliges cuáles.
- Volumen separado para ti y para los demás.
- Empareja el volumen de todos los sonidos y evita los picos que revientan oídos.
- Atajos de teclado globales, uno por sonido, que eliges tú. Avisa si otro programa ya usa esa combinación.
- Recorta un sonido viendo su onda. El original se conserva entero, así que siempre puedes deshacerlo.
- Efectos por sonido: tono, velocidad, eco y saturado. Tampoco tocan el original.
- Más usados: tus ocho sonidos más tocados, siempre a mano. La cuenta no sale de tu PC.
- Mando desde el celular: escanea un código y toca tus sonidos desde el teléfono, por tu wifi. Viene apagado.
- Rueda de sonidos: mantén una tecla, mueve el ratón hacia uno de tus ocho primeros favoritos y suelta. Se activa en Ajustes.
- Guarda como botón los últimos 10 segundos de lo que sonó en el PC. Viene apagado, vive en memoria y nada llega al disco hasta que lo pides.
- Quita el ruido de fondo de tu micrófono sin tocar los sonidos. Viene apagado.
- Medidor de tu micrófono.
- Favoritos, categorías, buscador, emojis y ocho colores.
- Nueve temas: Grafito, Medianoche, Cyberpunk, Neón, Atardecer, Terminal, Consola portátil, Noventas y Cómic.
- Si desconectas el micrófono o los audífonos, se recupera sola.
- Sin cuentas, sin nube y sin telemetría: todo queda en tu PC. Solo se conecta a internet cuando tú lo pides: en «Importar de Discord», para bajar los audios que elijas y las imágenes de la lista, y al pulsar «Buscar actualizaciones», que consulta este repositorio.
- Se actualiza desde Ajustes. Cada versión va firmada y Quipboard rechaza las que no lo estén.

![Ocho de los temas: cambian los colores, la letra y la forma de los botones](docs/temas.png)

## Cómo usarla

Quipboard usa [VB-CABLE](https://www.vb-cable.com), una app de VB-Audio. Es donationware: todas las contribuciones son bienvenidas. Viene en el instalador, sin cambios. Al abrir Quipboard por primera vez, una guía lo instala con un botón (Windows pide permiso y hay que reiniciar) y comprueba tu micrófono, tus audífonos y lo que oyen los demás.

**[Descarga el instalador](https://github.com/Burgos100/quipboard/releases)** (Windows 11 de 64 bits). No está firmado: si Windows muestra un aviso, elige «Más información» y «Ejecutar de todas formas».

Para crearlo tú necesitas [Rust](https://rustup.rs), [Node.js](https://nodejs.org) y las [herramientas de C++ de Microsoft](https://v2.tauri.app/start/prerequisites/):

```powershell
npm install
npm run instalador
```

Queda en `instalador`. La primera vez descarga VB-CABLE de la web de VB-Audio y comprueba que sea el paquete revisado. Se instala solo para tu usuario y no pide administrador. Al desinstalar se conservan tus sonidos, salvo que marques borrarlos.

Para probarla sin instalar: `npm run tauri dev`.

**Mientras uses CABLE Output, Quipboard debe estar abierta**: tu voz pasa por ella. Al dejar de usarla, vuelve a elegir tu micrófono de siempre.

Si un juego corre como administrador, la rueda solo funciona abriendo también Quipboard como administrador; así, eso sí, no podrás soltar archivos en la ventana. En pantalla completa exclusiva puede no verse: usa «ventana sin bordes».

Si tus amigos no oyen un sonido, o se corta a la mitad, lo está borrando el filtro de Discord: quita todo lo que no parece una voz. En sus ajustes de voz elige el perfil de entrada **Estudio** o, si no aparece, apaga la supresión de ruido, la cancelación de eco, la ganancia automática y la sensibilidad automática. Para que no se oiga el ruido de tu pieza, activa en Quipboard **Quitar el ruido de mi micrófono**: limpia tu voz antes de sumar los sonidos.

## El celular de mando

1. En Quipboard, pulsa **Celular** y **Encender**. Si Windows pregunta por el firewall, permítelo en redes privadas.
2. Escanea el código con la cámara del celular, conectado al mismo wifi que el PC.
3. Guarda la página en la pantalla de inicio para la próxima vez.

Si no carga, revisa en Windows que tu red de casa esté como «Red privada». Quien tenga el código puede tocar tus sonidos, y los pedidos viajan sin cifrar por tu red: no lo uses en un wifi público. **Apagar** desvincula todos los celulares.

## Importar de Discord

1. Copia en Discord la lista de tus sonidos con el [plugin de Quipboard para Vencord](https://github.com/Burgos100/quipboard-vencord): escribe `/quipboard` en cualquier chat. También sirve el enlace de un solo sonido (`https://cdn.discordapp.com/soundboard-sounds/…`).
2. En Quipboard, abre **Importar de Discord** y pégala.
3. Escucha, marca los que quieras y agrégalos. Quedan en una categoría con el nombre de su servidor.

Vencord modifica Discord y **va contra sus términos de servicio**: úsalo bajo tu propio riesgo. Los sonidos son de quien los subió; respeta sus derechos.

## Antes de grabar a otros

«Guardar lo último» también recoge las voces de tus amigos. Avísales, y apágalo en llamadas privadas: en muchos lugares grabar sin avisar es ilegal.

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
npm test                 # atajos, contraste de los temas y lectura de la lista de Discord
```

## Licencia

[MIT](LICENSE). Las tipografías Barlow y Barlow Condensed usan la licencia SIL Open Font 1.1. Las de todos los componentes están en [licencias.txt](src-tauri/licencias.txt) y en Ajustes, dentro de la app.

No tiene relación con VB-Audio ni con Discord. No hay garantía de que los juegos con anti-cheat acepten este tipo de programas.
