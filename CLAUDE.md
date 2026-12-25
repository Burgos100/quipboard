# Quipboard

Botonera de sonidos (soundboard) para Windows 11. Inspirada en la categoría de Soundpad, con diseño, marca y código propios: no copiar su interfaz, nombre, textos ni recursos.

**Habla y escribe en español**: respuestas, documentación, textos de la app y commits.

## Estado

**Fase 0 en curso.** El prototipo de consola está en `fase0/` (`cargo test --release`; `fase0 autoprueba` comprueba el audio real). Probado con un amigo en Discord: se oyen voz y sonido. Falta que el usuario pruebe 30 minutos seguidos, atajos en juegos y el chat de voz de un juego. Resultados y plan completo en `PLAN.md`: léelo antes de proponer cambios. 

**Fase 1 en curso.** El motor está en `crates/motor`, sin interfaz. `cargo test -p motor` no necesita dispositivos. Con el cable real: `--example verificar` (envía un tono: **no usarlo si el usuario está en una llamada**) y `--example consola` (manual). `verificar` pasó; falta que el usuario desenchufe el USB con `consola`.

**Fases 2, 3 y 4 en curso.** App Tauri en `src-tauri/` (`biblioteca.rs` guarda, `main.rs` conecta con el motor) y ventana Svelte en `ui/`. `npm run tauri dev` la abre; `npm run build` debe ir antes de `cargo test --workspace`, que necesita `dist/`; `npm test` prueba las reglas de atajos. Hechos: panel al estilo de Discord (`Panel.svelte`, `Ficha.svelte`), importar de Discord (`Discord.svelte`, `discord.ts`; la lista la copia el plugin del repositorio hermano `../Quipboard-Vencord`), temas (`ui/temas.css`, `temas.ts`; se guardan en `localStorage` y en los estilos no van colores fijos, sino variables), recorte (`Recorte.svelte`; el WAV no se toca), efectos (`crates/motor/src/efectos.rs`, `Efectos.svelte`), más usados (`usos.json`, `secciones.ts`), mando del celular (`celular.rs`, `Celular.svelte`; la página del teléfono es `celular.html` con `Mando.svelte`; las copias `--debug` solo escuchan en este PC para no abrir el aviso del firewall), rueda (`rueda.rs`, `Rueda.svelte`; el usuario confirmó que funciona), medidor, ruido del micrófono (`microfono.rs`, `LimpiarVoz.svelte`; solo a la voz, para no depender de Krisp, que borra los sonidos), atajos (`ui/atajos.ts`, `registrar_atajos`) y guardar lo último (`crates/motor/src/captura.rs`). También la guía de primer arranque (`ui/Guia.svelte`, `crates/motor/src/prueba.rs`) y el instalador NSIS sin firma (`npm run instalador`, que regenera `src-tauri/licencias.txt`; hazlo al cambiar dependencias). **El usuario ya la tiene instalada y con datos reales en `%LOCALAPPDATA%\io.github.burgos100.quipboard`: nunca borrarlos.** No simular teclado ni ratón si el usuario tiene un juego abierto: pregunta antes. Para probar, compila con `--config` y otro `identifier`. Faltan: soltar archivos con el ratón, escuchar con sonidos reales y atajos dentro de juegos.

El nombre es **Quipboard**; antes fue Botonazo y Metebulla.

**Publicar una versión:** `npm run instalador` firma la actualización con `~/.tauri/quipboard.key`, que no se sube ni se pierde: sin ella, las apps instaladas rechazan las versiones nuevas. Primero se crea la release y después se copia `instalador/actualizacion.json` a la raíz y se sube, porque es lo que consulta la app.

Actualiza esta sección al cerrar cada fase.

## Decisiones tomadas

- **Sin APO propio por ahora.** Se usa VB-CABLE. Desde la 0.6 viaja sin cambios en el instalador (`instalador.mjs` baja el paquete con su SHA-256 fijo) y la guía lo instala con `-i -h`; su web lo permite si se nombra www.vb-cable.com y que es donationware.
- La salida va detrás de la interfaz `SalidaAOtros`. El núcleo le entrega **solo los sonidos**; capturar y mezclar el micrófono es asunto de cada salida. Así un APO puede sustituir al cable.
- Stack: Rust (audio y atajos), Tauri 2, Svelte + Vite. Audio con el crate `wasapi`, no `cpal`.
- Formato interno: 48 kHz, estéreo, `f32`. Modo compartido, por eventos.
- Datos en JSON + WAV en `%LOCALAPPDATA%`. Sin base de datos, nube ni telemetría. Red solo cuando el usuario la pide: «Importar de Discord», limitada por la CSP, «Buscar actualizaciones» y el mando del celular, que solo atiende a la red local y con clave.
- Prioridad: Discord. El chat de voz de los juegos es deseable.
- MVP = fases 0 a 4, incluida "guardar lo último que sonó". Recorte y rueda van en la 1.0.

## Reglas

- Hilos de audio: sin reservar memoria, sin bloqueos, sin disco, sin registro.
- Captura del sistema: apagada por defecto, con indicador visible y solo en RAM hasta que el usuario pulse.
- Nunca activar `DisableProtectedAudioDG` en PCs de usuarios.
- Juegos: no inyectar, no leer su memoria, no simular teclas.
- En `PLAN.md`, [V] es verificado y [S] supuesto. Al comprobar un [S], corrige el plan.
- Pide permiso antes de instalar programas en el PC.
- El repositorio es público: nada de datos personales. Van en `CLAUDE.local.md`, que no se sube.
