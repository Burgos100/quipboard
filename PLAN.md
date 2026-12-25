# Quipboard: plan de proyecto

Botonera de sonidos para Windows 11. Plan redactado el 21-12-2026.

**Cómo leer este documento**

- **[V]** = verificado en la fuente enlazada (o en este PC, cuando se indica).
- **[S]** = supuesto razonable sin confirmar. Cada supuesto importante tiene una fase donde se comprueba.
- Lo que no lleva marca es una decisión de diseño de este plan, y se puede cambiar.

---

## 1. Objetivo y alcance

**Objetivo.** Pulsar un botón o un atajo, sin salir del juego, y que el sonido se oiga en tus auriculares y también en el chat de voz, mezclado con tu micrófono. Ligera y con diseño propio.

**Éxito significa:** en una partida real con Discord, tus amigos oyen tu voz y tus sonidos sin cortes, y guardar "lo que acaba de sonar" cuesta una sola tecla.

### Alcance por versión

| Función | MVP (0.1) | 1.0 | Después |
|---|:---:|:---:|:---:|
| Arrastrar audios y que aparezcan como botones | x | | |
| Mezcla de micrófono real + sonidos hacia el cable | x | | |
| Volumen "para mí" y "para los demás" | x | | |
| Atajo global por sonido | x | | |
| Atajo para cortar todo | x | | |
| Volumen parejo (normalización + limitador) | x | | |
| Primer arranque guiado con VB-CABLE | x | | |
| **Guardar lo último que sonó (10 s)** | x | | |
| Recorte con forma de onda (hecho) | | x | |
| Rueda de sonidos (hecha y probada por el usuario) | | x | |
| Más usados, efectos por sonido y mando desde el celular (hechos) | | x | |
| Instalador público firmado | | x | |
| Pulsar por ti la tecla de "pulsar para hablar" | | | por decidir (sección 16) |
| Audios Opus en contenedor OGG | x | | |
| Importar los sonidos de tus servidores de Discord | x | | |
| APO propio, sin cable de terceros | | | x (sección 17) |

### Queda fuera

- Cuentas, nube, tienda o buscador de sonidos en línea, telemetría.
- Efectos sobre la voz (los de cada sonido sí existen), ecualizador.
- Windows 10, macOS y Linux.
- Descarga de audio de YouTube o Spotify.
- Copiar la interfaz, el nombre, los textos o los recursos de Soundpad. Solo se comparte la categoría.

---

## 2. Cómo funciona, en simple

Un cable de audio virtual es un par de dispositivos falsos: lo que entra por **CABLE Input** (un "altavoz") sale por **CABLE Output** (un "micrófono"). [V: [página de VB-CABLE](https://vb-audio.com/Cable/)]

```
 tu micrófono ──┐
                ├─► Quipboard ─► CABLE Input ═══► CABLE Output ─► Discord / juego
 tus sonidos ───┤
                └────────────► tus auriculares (solo los sonidos)
```

Dos consecuencias que la app debe comunicar siempre:

1. En Discord o en el juego hay que elegir **CABLE Output** como micrófono.
2. **Si Quipboard está cerrada, los demás no te oyen**, porque tu voz pasa por ella. Por eso hay icono en la bandeja, inicio con Windows opcional y aviso al salir.

---

## 3. Experiencia de usuario

### 3.1 Primer arranque guiado

Cada paso se comprueba solo; no se avanza con un simple "Siguiente" si algo falta.

| Paso | Qué ve el usuario | Comprobación automática |
|---|---|---|
| 1. Cable | "Quipboard usa VB-CABLE, una app gratuita de VB-Audio (donationware)". Botón a la web oficial y pasos: extraer el zip, ejecutar como administrador, reiniciar | Aparecen los dos extremos del cable. El paso se guarda, así que tras reiniciar continúa donde estaba |
| 2. Altavoz correcto | Solo si hace falta: "Windows ha puesto el cable como altavoz; por eso no oyes nada". Botón a los ajustes de sonido | La salida predeterminada no es el cable |
| 3. Micrófono | Lista de micrófonos y medidor en vivo: "Di algo" | Llega señal. Si no, enlace a los permisos de micrófono |
| 4. Auriculares | Elegir salida y "Probar" | El usuario confirma que lo oyó |
| 5. Prueba completa | "Habla y pulsa este botón" | La app graba CABLE Output y detecta voz + sonido; permite escucharlo |
| 6. Tu app de voz | Discord: elegir CABLE Output y revisar la supresión de ruido. Chat del juego: elegirlo en sus ajustes de voz o, si no deja, ponerlo como micrófono predeterminado de Windows | Manual |
| 7. Captura | Explica "guardar lo último que sonó" y pregunta si se activa | Decisión explícita; apagada por defecto |

Base de estos pasos:

- La instalación exige extraer el zip, ejecutar como administrador y reiniciar. [V: [manual de VB-CABLE](https://vb-audio.com/Cable/VBCABLE_ReferenceManual.pdf), p. 4]
- Windows puede poner el cable recién instalado como dispositivo predeterminado, y entonces dejas de oír el PC. [V: mismo manual, apartado "Set VB-Cable as default device"]
- Las apps de escritorio dependen del interruptor "Permitir que las aplicaciones de escritorio accedan al micrófono". [V: [soporte de Microsoft](https://support.microsoft.com/en-us/windows/turn-on-app-permissions-for-your-microphone-in-windows-94991183-f69d-b4cf-4679-c98ca45f577a)]
- La supresión de ruido y la cancelación de eco pueden borrar los sonidos. Soundpad recomienda desactivarlas. Con Krisp, eco y ganancia automática encendidos, los amigos del usuario no entendían los sonidos; al cambiar esos ajustes se oyeron bien (22-12-2026). [V: [FAQ de Soundpad](https://www.leppsoft.com/soundpad/en/help/faq)] Los nombres exactos de los menús de Discord no se pudieron comprobar (su web bloqueó la consulta): se revisan al escribir el paso 6.

### 3.2 Pantalla principal

**Cambió el 21-12-2026, a pedido del usuario:** ahora se organiza como el panel de sonidos de Discord, con marca e iconos propios. Buscador arriba, columna de iconos a la izquierda, secciones plegables (Favoritos, una por categoría y «Sin categoría»), fichas bajas con emoji y, al pasar el ratón, escuchar solo tú, favorito y editar. El dibujo de abajo es el diseño anterior.

```
┌────────────────────────────────────────────────────────────────────┐
│ QUIPBOARD                             ● EN VIVO   mic ▮▮▮▮▯▯   ─ □ × │
├────────────────────────────────────────────────────────────────────┤
│ [ Todos ] [ Memes ] [ Partidas ] [ + ]               buscar...      │
│                                                                    │
│  ┌────────────┐ ┌────────────┐ ┌────────────┐ ┌────────────┐       │
│  │ BOCINA     │ │ REDOBLE    │ │ GRILLOS    │ │ FALLASTE   │       │
│  │            │ │ ▓▓▓▓░░░░   │ │            │ │            │       │
│  │ 1.2s  Num1 │ │ 3.0s  Num2 │ │ 4.8s  Num3 │ │ 0.9s    -- │       │
│  └────────────┘ └────────────┘ └────────────┘ └────────────┘       │
│  ┌────────────┐ ┌ ─ ─ ─ ─ ─ ─┐                                     │
│  │ CAPTURA    │   suelta aquí                                       │
│  │ 21:43      │ │ tus audios │                                     │
│  └────────────┘ └ ─ ─ ─ ─ ─ ─┘                                     │
├────────────────────────────────────────────────────────────────────┤
│ Para mí  ───●─────   Para los demás  ─────●──                      │
│ [ ■ CORTAR TODO  Num0 ]     [ ◉ GUARDAR LO ÚLTIMO  Num. ]          │
└────────────────────────────────────────────────────────────────────┘
```

- Clic: suena. Clic derecho: renombrar, color, categoría, volumen, atajo, recortar, eliminar.
- Cada botón muestra su progreso mientras suena.
- Al repetir un sonido que ya suena: **reiniciar** (por defecto), superponer o detener. Se elige por sonido.
- El indicador tiene tres estados con texto, no solo color: **EN VIVO**, **SIN CABLE** y **SIN MICRÓFONO**. Pulsarlo lleva a la solución.
- Eliminar un sonido pide confirmación y manda el archivo a la Papelera.

### 3.3 Editor de recorte (1.0)

```
┌──────────────────────────────────────────────────────────────┐
│ Captura 21:43                                                │
│        ┃                               ┃                     │
│  ··▁▂▁·┃▂▅█▇▅▃▂▁▂▄▇█▆▄▂▁▁▂▃▅▆▅▃▂▁▁▂▃▄▃▂┃▁··▁▁··              │
│        ┃                               ┃                     │
│     2.10 s         [ ▶ Escuchar ]    7.45 s                  │
│  Volumen ────●───   Atajo [ Num5 ]     [ Cancelar ][ Guardar ]│
└──────────────────────────────────────────────────────────────┘
```

Hecho en `ui/Recorte.svelte`, desde «Editar sonido». El campo es `recorte: [desde, hasta]` en milisegundos, y el volumen parejo se vuelve a medir sobre el trozo.

El recorte **no destruye** el audio: solo guarda inicio y fin. "Escuchar" suena únicamente en tus auriculares.

### 3.4 Rueda de sonidos (1.0)

```
                 Bocina
          Fallaste     Redoble
       Captura     ◉      Grillos      mantener tecla → mover → soltar
           Risa        Aplauso         soltar en el centro = nada
                  Gol
```

Hecha en `src-tauri/src/rueda.rs` y `ui/Rueda.svelte`: los primeros ocho favoritos, sin `hueco_rueda`. La ventana existe solo si tiene tecla asignada, y el ratón se escucha solo mientras está abierta.

Ventana transparente, siempre encima y sin robar el foco. Ocho huecos. Límites en juegos: sección 8.

### 3.5 Ajustes y bandeja

- Ajustes: micrófono, auriculares, captura (sí/no), atajos generales, iniciar con Windows, repetir el asistente, créditos y licencias.
- Bandeja: abrir, cortar todo, pausar captura, salir. Cerrar la ventana la deja en la bandeja; la primera vez se explica.

### 3.6 Dirección visual

**Reemplazada por el panel de la sección 3.2:** grises fríos y fichas planas. Siguen el amarillo reservado para lo que suena, los ocho colores (en la inicial de los sonidos sin emoji) y la letra Barlow.

**Temas (22-12-2026):** nueve, cada uno un bloque de variables en `ui/temas.css`. `temas.test.ts` exige contraste 4.5:1 en el texto de todos. El amarillo reservado es de Grafito; cada tema tiene su propio color para lo que suena. Las letras que no trae Windows van incluidas.

**Idea original: una caja de ritmos de escritorio.** Botones gruesos que se hunden al pulsarlos.

- **Fondo:** grafito cálido, casi negro (`#171513`), sin degradados azul-violeta.
- **Botones:** color sólido elegido por el usuario en una paleta cerrada de ocho tonos (mostaza, teja, musgo, petróleo, ciruela, arena, coral, hielo).
- **Acento único:** amarillo señal (`#F5C518`) reservado para "sonando" y "en vivo".
- **Letra:** una condensada pesada para los nombres y una monoespaciada para tiempos y atajos. Candidatas: Barlow Condensed y JetBrains Mono, incluidas en la app. Confirmar su licencia antes de incluirlas. [S]
- **Movimiento:** hundimiento del botón y barra de progreso. Nada animado en reposo, para no gastar CPU mientras juegas.
- **Accesibilidad:** todo utilizable con teclado, foco visible, contraste mínimo 4.5:1 en texto y respeto a "reducir movimiento".

---

## 4. Arquitectura

### 4.1 Diagrama

```
┌─────────────────────── proceso Quipboard (Rust) ───────────────────────┐
│                                                                       │
│  Interfaz (WebView2)          Núcleo                                  │
│  ┌─────────────────┐ comandos ┌──────────────┐    ┌────────────────┐  │
│  │ Svelte          │─────────►│ Control      │◄───│ Atajos globales│  │
│  │ principal/rueda │◄─────────│ estado único │    └────────────────┘  │
│  └─────────────────┘ eventos  └──┬────────┬──┘    ┌────────────────┐  │
│                                  │        └──────►│ Biblioteca     │  │
│                                  │ órdenes        │ JSON + WAV     │  │
│                    ┌─────────────┼─────────────┐  └────────────────┘  │
│                    ▼             ▼             ▼                      │
│             ┌───────────┐ ┌─────────────┐ ┌───────────┐               │
│             │ Monitor   │ │ SalidaAOtros│ │ Captura   │               │
│             │auriculares│ │  (interfaz) │ │ últimos   │               │
│             └───────────┘ └──────┬──────┘ │ 10 s      │               │
│                                  │        └───────────┘               │
│                        ┌─────────┴─────────┐                          │
│                        ▼                   ▼                          │
│                  ┌───────────┐       ┌ ─ ─ ─ ─ ─ ┐                    │
│                  │SalidaCable│         SalidaApo                      │
│                  │mic+mezcla │       │ (futuro)  │                    │
│                  └───────────┘       └ ─ ─ ─ ─ ─ ┘                    │
└───────────────────────────────────────────────────────────────────────┘
```

### 4.2 La interfaz que permite cambiar a un APO

El corte está puesto en un sitio concreto: **el núcleo entrega solo los sonidos; quien sabe del micrófono es la salida.**

- Con el **cable**, `SalidaCable` captura el micrófono, lo mezcla con los sonidos y escribe en CABLE Input.
- Con un **APO**, el micrófono ya pasa por el APO dentro de Windows. `SalidaApo` solo tendría que mandarle los sonidos.

Si la interfaz recibiera "audio ya mezclado con el micrófono", el APO obligaría a rehacer el motor. Contrato orientativo:

```rust
trait SalidaAOtros {
    /// `sonidos` rellena bloques de 48 kHz, estéreo, f32, SOLO con los sonidos.
    fn abrir(&mut self, cfg: &ConfigSalida, sonidos: FuenteDeBloques) -> Result<()>;
    fn cerrar(&mut self);
    fn estado(&self) -> EstadoSalida; // Activa, SinDispositivo, SinMicrofono, Error
}
```

En la 0.1 hay una implementación real (`SalidaCable`) y una de prueba que escribe en memoria.

### 4.3 Estructura del repositorio

```
Quipboard/
  Cargo.toml              espacio de trabajo
  crates/motor/           audio puro: mezcla, voces, limitador, WASAPI. No conoce Tauri
  src-tauri/              app: comandos, atajos, biblioteca, bandeja, instalador
  ui/                     Svelte + Vite
  PLAN.md  CLAUDE.md
```

Dos crates y no más: separar el motor permite probarlo sin abrir ventanas.

---

## 5. Flujo de audio

### 5.1 Formato interno

**48 kHz, estéreo, `f32`** en toda la app. VB-CABLE usa por defecto estéreo a 48 kHz en Windows 10/11 [V: [manual](https://vb-audio.com/Cable/VBCABLE_ReferenceManual.pdf), "Set VB-Cable Audio format"], así que se evita una conversión.

Todos los dispositivos se abren en **modo compartido, por eventos**. Si un dispositivo usa otro formato, Windows convierte con `AUTOCONVERTPCM` + `SRC_DEFAULT_QUALITY`. [V: [Microsoft](https://learn.microsoft.com/en-us/windows/win32/coreaudio/audclnt-streamflags-xxx-constants)] Nada de modo exclusivo: bloquearía el dispositivo para los demás programas. [V: [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio)]

### 5.2 Hilos

| Hilo | Lo despierta | Trabajo | Tiempo real |
|---|---|---|:---:|
| `mic` | Evento del micrófono | Copia a la cola del micrófono | sí |
| `cable` | Evento de CABLE Input | Lee micrófono + voces, mezcla, limita, escribe | sí |
| `monitor` | Evento de los auriculares | Mezcla solo voces, limita, escribe | sí |
| `captura` | Evento de loopback | Escribe en el anillo de 10 s | sí |
| `control` | Órdenes y avisos de dispositivos | Abre, cierra y reconstruye flujos | no |
| `trabajo` | Bajo demanda | Decodifica, mide volumen, guarda en disco | no |
| principal | Tauri | Ventana y atajos | no |

**Reglas de los hilos de tiempo real:** sin reservar memoria, sin bloqueos, sin disco y sin registro de texto. Se comunican con colas sin bloqueo y variables atómicas, y se registran en MMCSS como "Pro Audio".

### 5.3 Camino completo

```
Micrófono ─► [mic] ─► cola ─► corrector de deriva ─► x vol. mic ─┐
                                                                 ├─► + ─► limitador ─► CABLE Input
Sonidos en memoria ─► voces A ─► x "para los demás" ─────────────┘

Sonidos en memoria ─► voces B ─► x "para mí" ─► limitador ─► auriculares

Todo el PC menos Quipboard ─► loopback ─► anillo de 10 s en RAM
```

**Dos juegos de voces (A y B).** Micrófono, cable y auriculares tienen relojes distintos. En vez de sincronizarlos, cada salida reproduce su propia copia de la voz desde la misma memoria. La única unión real entre relojes es micrófono → cable.

### 5.4 Deriva de reloj del micrófono

Aunque ambos digan 48 kHz, difieren en unas partes por millón, y la cola acabaría vacía o llena. Se usa `rubato::Slip`, pensado para esto: mete o quita una muestra de vez en cuando con un fundido corto, sin añadir retardo y con muy poca CPU. [V: [documentación de Slip 5.1.1](https://docs.rs/rubato/5.1.1/rubato/struct.Slip.html)]

- Objetivo de llenado: 10 a 20 ms. La relación se ajusta lentamente según el llenado medio.
- Si se oyen artefactos, se cambia por `rubato::Async`, que remuestrea de verdad a cambio de más CPU y algo de retardo.
- Cola vacía: silencio con fundido corto, nunca repetir datos. Cola desbordada: descartar lo más antiguo.

### 5.5 Remuestreo de archivos

Al importar, una sola vez y sin prisa: `rubato::Fft`, recomendado por sus autores para relaciones fijas. [V: [rubato](https://github.com/HEnquist/rubato)] Al reproducir no se convierte nada.

### 5.6 Reproducción y memoria

- Máximo 32 voces a la vez; si se supera, se corta la más antigua con fundido.
- El audio se guarda en 16 bits: unos 0,19 MB por segundo.
- Se lee al pulsar y se conserva en una caché de 64 MB de lo más reciente. Los sonidos con atajo se precargan hasta llenar esa caché.
- Límite de 5 minutos por sonido. No es un reproductor de música.
- **Cortar todo:** fundido de 10 ms en ambas salidas. El micrófono sigue.

### 5.7 Volumen parejo

1. **Al importar**, se mide la sonoridad (EBU R128, crate `ebur128`) y se guarda una ganancia hacia **-16 LUFS**. Valor inicial, a afinar de oído.
2. Los clips de menos de 400 ms no llenan un bloque de medida R128: en ellos se usa el volumen eficaz (RMS). La subida máxima es de +12 dB para no inflar ruido.
3. **Limitador** al final de cada salida, con techo de -1 dBFS y 2 ms de anticipación. Protege los oídos y evita saturar. Es código propio y corto, con prueba.

La ganancia de normalización no toca el archivo y se puede apagar por sonido.

### 5.8 Guardar lo último que sonó

- Se usa **loopback por proceso en modo exclusión**, indicando el propio Quipboard: captura todo lo demás y no se graba a sí misma. Requiere Windows 10 compilación 20348 o posterior, así que Windows 11 cumple. [V: [Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/audioclientactivationparams/ns-audioclientactivationparams-audioclient_process_loopback_params)]
- El crate `wasapi` lo ofrece con `new_application_loopback_client(pid, false)`. **Cuidado:** su comentario dice que `false` captura "solo el proceso", pero el código aplica el modo *exclusión*, que es el que queremos. [V: [código fuente](https://github.com/HEnquist/wasapi-rs/blob/master/src/api.rs)] Se comprueba en la fase 0.
- Varios métodos no funcionan en ese modo (formato de mezcla, periodo, tamaño de búfer). [V: mismo archivo] Por eso el formato se fija a mano: 48 kHz, estéreo, `f32`.
- Anillo en RAM: 10 s ocupan unos 3,8 MB. **Nada toca el disco hasta que pulsas.**
- Si no suena nada, puede que Windows no entregue bloques. [S] El anillo se rige por marcas de tiempo y rellena los huecos con silencio.
- Al pulsar: copia del anillo → recorte de silencios en los extremos → WAV → botón nuevo "Captura HH:MM", con aviso breve.
- **Plan B:** loopback normal del dispositivo de salida. Funciona siempre, pero incluiría los sonidos de Quipboard.
- Tu micrófono no se graba, porque el loopback solo recoge lo que se reproduce. Las voces de tus amigos **sí** (sección 10).

### 5.9 Latencia

| Tramo | Objetivo | Base |
|---|---|---|
| Atajo → sonido en auriculares | ≤ 50 ms | Meta |
| Captura del micrófono | ~10 ms | Periodo compartido habitual [V: [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/low-latency-audio)] |
| Cola + mezcla | 10 a 20 ms | Diseño |
| Escritura en el cable | 10 a 20 ms | Diseño |
| **Total de Quipboard** | **≤ 50 ms** | Meta |
| VB-CABLE | a medir | Ajuste de fábrica: 7168 muestras de "Max Latency", equivalentes a 149 ms a 48 kHz [V: [manual](https://vb-audio.com/Cable/VBCABLE_ReferenceManual.pdf), pp. 10-15] |

El manual trata esos 7168 como un máximo ajustable y aconseja 3 × el mayor búfer en uso. El retardo real se mide en la fase 0. Si molesta, se documenta cómo bajarlo en el panel de VB-CABLE; guardar el cambio exige abrir ese panel como administrador. [V para la frecuencia interna; S para la latencia]

Un poco de retardo en la voz no se nota al hablar, ya que Quipboard no te devuelve tu propia voz.

### 5.10 Dispositivos desconectados o cambiados

Windows avisa mediante `IMMNotificationClient`. [V: [Microsoft](https://learn.microsoft.com/en-us/windows/win32/coreaudio/device-events)] Ese aviso solo manda un mensaje a `control`; nunca reconstruye nada desde ahí.

| Situación | Respuesta |
|---|---|
| Se desconecta el micrófono | Los sonidos siguen. Estado SIN MICRÓFONO. Vuelve solo al reconectarlo |
| Se desconectan los auriculares | Sigue la salida a los demás. El monitor pasa a la salida predeterminada |
| La salida predeterminada pasa a ser el cable | No se usa como monitor, porque duplicaría los sonidos. Se avisa |
| Desaparece el cable | Estado SIN CABLE y botón al asistente |
| El PC despierta de suspensión | Se reconstruyen todos los flujos |
| El flujo da error | Reintentos a 0,25, 0,5, 1 y 2 s, y luego cada 5 s |

- Los dispositivos se guardan por identificador; el nombre sirve solo para mostrarlos y como respaldo.
- El micrófono elegido **nunca** puede ser CABLE Output: crearía un bucle. Se bloquea en la interfaz y en el motor.

---

## 6. Tecnología y versiones

Versiones estables y fechas consultadas el 21-12-2026 en crates.io y npm. Todas existen y tuvieron publicación en 2026, salvo `hound`.

### Rust

| Crate | Versión | Publicada | Licencia | Para qué |
|---|---|---|---|---|
| [tauri](https://crates.io/crates/tauri) | 2.13.1 | 12-12-2026 | Apache-2.0 / MIT | Ventanas, bandeja, empaquetado |
| [tauri-plugin-global-shortcut](https://crates.io/crates/tauri-plugin-global-shortcut) | 2.4.1 | 10-10-2026 | Apache-2.0 / MIT | Atajos globales |
| [tauri-plugin-single-instance](https://crates.io/crates/tauri-plugin-single-instance) | 2.5.5 | 28-10-2026 | Apache-2.0 / MIT | Una sola copia abierta |
| [tauri-plugin-autostart](https://crates.io/crates/tauri-plugin-autostart) | 2.7.0 | 01-10-2026 | Apache-2.0 / MIT | Iniciar con Windows |
| [wasapi](https://crates.io/crates/wasapi) | 0.28.0 | 28-11-2026 | MIT | Captura, salida, loopback, avisos |
| [windows](https://crates.io/crates/windows) | 0.101.0 | 30-11-2026 | MIT / Apache-2.0 | MMCSS, Raw Input |
| [symphonia](https://crates.io/crates/symphonia) | 0.6.1 | 13-08-2026 | MPL-2.0 | Decodificar audio |
| [rubato](https://crates.io/crates/rubato) | 5.1.1 | 10-12-2026 | MIT / Apache-2.0 | Remuestreo y deriva |
| [rtrb](https://crates.io/crates/rtrb) | 0.4.1 | 25-10-2026 | MIT / Apache-2.0 | Colas sin bloqueo |
| [ebur128](https://crates.io/crates/ebur128) | 0.1.11 | 26-10-2026 | MIT | Medir sonoridad |
| [hound](https://crates.io/crates/hound) | 3.5.1 | 25-09-2023 | Apache-2.0 | Leer y escribir WAV |
| [serde_json](https://crates.io/crates/serde_json) | 1.0.157 | 07-12-2026 | MIT / Apache-2.0 | Guardar ajustes |
| [uuid](https://crates.io/crates/uuid) | 1.29.3 | 17-11-2026 | Apache-2.0 / MIT | Identificar sonidos |

- **`hound`** lleva tres años sin publicar. WAV es un formato estable y el crate se usa mucho (unos 8 millones de descargas recientes), así que se acepta.
- **`wasapi` y no `cpal`** ([0.18.2](https://crates.io/crates/cpal), también activo): `wasapi` da directamente loopback por proceso, avisos de dispositivos y conversión automática. [V: [README](https://github.com/HEnquist/wasapi-rs)] La app es solo para Windows, así que lo multiplataforma no aporta.
- **`windows`** debe coincidir con la versión que use `wasapi` por dentro. Comprobado: `wasapi` 0.28.0 usa **0.62.2**, así que se fija esa y no la 0.101.0 de la tabla.
- **Formatos:** WAV, MP3, FLAC, OGG Vorbis y M4A (AAC-LC). MP3, AAC y MP4 hay que activarlos en `symphonia`. **Symphonia no decodifica Opus**; lo hace `unsafe-libopus` 0.2, libopus traducido a Rust, que no necesita CMake. [V: [README de Symphonia](https://github.com/pdeljanov/Symphonia)] Para después existe [symphonia-adapter-libopus](https://crates.io/crates/symphonia-adapter-libopus) 0.3.0, compatible con `symphonia-core` 0.6.
- **MPL-2.0** (Symphonia) permite usarlo en una app cerrada; obliga a ofrecer el código de los archivos de Symphonia que se modifiquen. Se usa sin modificar. [S: lectura propia de la licencia]

### Interfaz

| Paquete | Versión | Nota |
|---|---|---|
| [@tauri-apps/cli](https://www.npmjs.com/package/@tauri-apps/cli) / [api](https://www.npmjs.com/package/@tauri-apps/api) | 2.13.1 / 2.13.0 | |
| [svelte](https://www.npmjs.com/package/svelte) | 5.63.0 | Poco peso en ejecución |
| [vite](https://www.npmjs.com/package/vite) | 8.4.5 | |
| [typescript](https://www.npmjs.com/package/typescript) | 7.1.2 | Compatibilidad con las herramientas de Svelte sin comprobar [S]; se fija en la fase 2 |

La forma de onda se dibuja en un `canvas` con picos calculados en Rust. No hace falta una librería.

**Sobre "ligera":** Tauri usa WebView2, que ya viene con Windows 11 [V: [Tauri](https://v2.tauri.app/distribute/windows-installer/)], así que el instalador es pequeño, pero la ventana abierta consume memoria de navegador. Metas a medir: menos de 1 % de CPU en reposo en la bandeja y menos de 150 MB en total. Si la memoria no baja al ocultar la ventana, se destruye y se recrea al abrirla.

---

## 7. Datos y archivos

```
%LOCALAPPDATA%\<identificador de la app>\
  ajustes.json          dispositivos, volúmenes, atajos generales
  biblioteca.json       sonidos y categorías
  biblioteca.bak.json   copia anterior válida
  sonidos\<id>.wav      48 kHz, estéreo, 16 bits
  registro\             errores técnicos, sin audio ni nombres de sonidos
```

```json
{
  "version": 1,
  "categorias": [{ "id": "c1", "nombre": "Memes" }],
  "sonidos": [{
    "id": "0b9c1f0e-...",
    "nombre": "Bocina",
    "color": "mostaza",
    "categoria": "c1",
    "duracion_ms": 1200,
    "inicio_ms": 0,
    "fin_ms": 1200,
    "volumen_db": 0.0,
    "ganancia_normalizacion_db": -3.4,
    "normalizar": true,
    "al_repetir": "reiniciar",
    "atajo": "Numpad1",
    "hueco_rueda": 0,
    "origen": "archivo"
  }]
}
```

- **JSON y no base de datos:** son cientos de sonidos, no millones, y se puede leer y copiar a mano.
- **Escritura segura:** archivo temporal, vaciado a disco y renombrado. La versión anterior queda como `.bak`. Si el JSON está dañado, se carga la copia y se avisa; **nunca** se sobrescribe con una biblioteca vacía.
- Los audios se **copian** al importar; mover o borrar el original no rompe nada.
- Si falta un WAV, el botón aparece marcado como "archivo perdido".
- `version` permite migrar. Una versión más nueva que la app no se abre para escribir.
- La importación valida duración, tamaño y formato. Un archivo dañado da un error legible y no afecta a los demás.
- Desinstalar no borra la biblioteca sin preguntar.

---

## 8. Atajos globales y límites en juegos

**Método:** `RegisterHotKey`, a través del plugin de Tauri. No instala ganchos de teclado ni inyecta nada en el juego.

### Lo verificado

| Hecho | Consecuencia |
|---|---|
| Falla si otra app ya registró la combinación ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey)) | Mostrar "ocupado por otra app" al asignar |
| F12 está reservada para depuradores y las combinaciones con Windows para el sistema (misma fuente) | No se permiten |
| `RegisterHotKey` solo avisa al pulsar. El plugin detecta que sueltas preguntando el estado de la tecla cada 10 ms ([código de global-hotkey](https://github.com/tauri-apps/global-hotkey/blob/dev/src/platform_impl/windows/mod.rs)) | La rueda depende de ese sondeo |
| Ese sondeo usa `GetAsyncKeyState`, que devuelve cero si el aislamiento de privilegios bloquea el acceso a la ventana activa ([Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getasynckeystate)) | **Con un juego como administrador, la rueda creería que soltaste la tecla al instante** |
| Un proceso normal no puede enganchar ni mandar mensajes a uno con más privilegios ([Microsoft](https://learn.microsoft.com/en-us/archive/blogs/vishalsi/what-is-user-interface-privilege-isolation-uipi-on-vista)) | Cambiar a ganchos no lo resuelve |

### Lo supuesto, a probar en la fase 0

- [S] El atajo se "come" la tecla: el juego no la recibe. Por eso se sugieren teclado numérico, F13-F24 o Ctrl+Alt+tecla, y se avisa al asignar una letra suelta.
- [S] La combinación es exacta: si corres con **Shift** pulsado, `Num1` podría no dispararse. Solución prevista: registrar también las variantes con Shift y Ctrl. Con el teclado numérico puede no bastar: con Bloq Num activo, Windows convierte Shift+Num1 en Fin.
- [S] Un atajo simple funciona aunque el juego sea administrador.

### Situaciones

- **Juego como administrador.** Quipboard arranca sin privilegios. Si detecta el problema, ofrece "Reiniciar como administrador" y no lo hace por defecto: Soundpad advierte que esto arregla los atajos, pero puede romper arrastrar y soltar. [V: [FAQ](https://www.leppsoft.com/soundpad/en/help/faq)]
- **Lo visto el 22-12-2026.** [V] Con un juego de administrador delante, Windows descarta el teclado y el ratón simulados por un proceso normal. La rueda reconoce el caso porque la tecla «se suelta» en menos de 15 ms, y avisa; no consulta al juego.
- **Pantalla completa exclusiva.** Los atajos deberían funcionar, pero la rueda puede no verse encima. [S] Se recomienda "ventana sin bordes".
- **La rueda y el mouse.** El mouse se lee con Raw Input en segundo plano (`RIDEV_INPUTSINK`), que permite recibirlo sin tener el foco. [V: [Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice)] El juego también lo recibe, así que **la cámara se moverá mientras eliges**. [S] Alternativa: elegir hueco con las teclas 1 a 8.
- **Anti-cheat.** El diseño evita lo que suele vigilarse: no inyecta, no lee memoria de otros procesos, no dibuja dentro del juego y no simula teclas. Aun así, **no se encontró una declaración oficial** de Valve o Riot que autorice botoneras o cables virtuales. No se debe prometer que sea seguro en todos los juegos.
- **Pulsar para hablar.** Si el juego lo usa, los sonidos solo salen mientras mantienes esa tecla. Simularla es posible, pero se acerca a la automatización: queda como pregunta abierta.

---

## 9. VB-CABLE: licencia y distribución

Fuentes: [licencias de VB-Audio](https://vb-audio.com/Services/licensing.htm) y [condiciones de uso, 3.4](https://shop.vb-audio.com/en/content/3-Terms-of-use), consultadas el 21-12-2026.

| Tema | Condición [V] |
|---|---|
| Uso privado | Gratis; donación voluntaria |
| Uso profesional | Hay que pagar licencia |
| Invitar a instalarlo desde su web | Gratis |
| Incluirlo en tu instalador, incluso en silencio | Permitido en apps gratuitas o comerciales, con el paquete sin modificar y si se mantiene el modelo donationware |
| Qué exige ese modelo | Que el usuario identifique VB-CABLE como app de VB-Audio y pueda donar. Hay que indicar el origen (www.vb-cable.com) y que es donationware |
| Si el usuario no puede identificarlo ni contribuir | El distribuidor compra licencias. Referencia: 3,61 € por unidad en 100 licencias |
| VB-CABLE A+B y C+D | No se pueden distribuir ni incluir |

Paquete actual: Driver Pack 46, de noviembre de 2026, para Windows XP a 11, incluido ARM64. [V: [web](https://vb-audio.com/Cable/)]

**Decisión: no incluirlo.** El asistente lleva a la web oficial. Es gratis, evita distribuir un controlador ajeno, siempre instala la versión actual y Quipboard no necesita permisos de administrador.

**En la app:** crédito visible en el asistente y en Ajustes, con enlace a la web y a la donación. Si algún día se quiere incluir, se escribe antes a VB-Audio.

---

## 10. Legal y privacidad

> Orientación general, no asesoría legal. Las leyes cambian según el país.

**Voces de otras personas.** "Guardar lo último" graba lo que suena en el PC, incluidas las voces de Discord y las llamadas de trabajo. En muchos lugares grabar una conversación sin avisar, o difundirla, tiene límites legales. [S]

**Audio con derechos.** Un trozo de canción, película o juego sigue siendo de su autor aunque dure 10 segundos. La app no incluye sonidos de terceros ni ofrece compartirlos.

**Contenido protegido (DRM).** Windows contempla que el audio protegido no se pueda capturar. [V: [Microsoft](https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording)] Algunas apps pueden grabarse en silencio. No se intentará esquivar.

**Reglas de diseño que salen de aquí:**

1. La captura viene **apagada**; se activa con una explicación clara.
2. Mientras está activa, hay un indicador visible en la ventana y en la bandeja.
3. Los 10 s viven solo en RAM y se pierden al pausar o salir. Solo tu tecla guarda algo.
4. Pausa rápida desde la bandeja, pensada para llamadas de trabajo.
5. Red: solo en «Importar de Discord», y solo con `cdn.discordapp.com` (lo impone la CSP de la ventana). La app no envía audio, uso ni errores. El registro no contiene audio ni nombres de sonidos.

**Marca.** "Soundpad" es de otra empresa: no se usa en el nombre, el icono ni la publicidad. Falta buscar "Quipboard" en el registro de marcas.

---

## 11. Riesgos

| # | Riesgo | Prob. | Impacto | Respuesta |
|---|---|:---:|:---:|---|
| 1 | La mezcla micrófono + sonido se corta o se retrasa | Media | Alto | Es la fase 0. Sin esto no se sigue |
| 2 | La supresión de ruido de Discord borra los sonidos | Alta | Alto | Paso del asistente; prueba real en la fase 0 |
| 3 | El usuario cierra la app y se queda sin voz | Alta | Alto | Bandeja, aviso al salir, inicio con Windows |
| 4 | VB-CABLE queda como altavoz y el PC parece mudo | Media | Alto | Detección y guía |
| 5 | Atajos o rueda fallan en ciertos juegos | Media | Medio | Matriz de pruebas; variantes con Shift; opción de administrador |
| 6 | El loopback que excluye a Quipboard no se comporta como se espera | Media | Medio | Prueba en la fase 0; plan B en 5.8 |
| 7 | Un anti-cheat objeta la app o el cable | Baja | Alto | No tocar el juego; no prometer nada |
| 8 | Crackeos con el juego usando toda la CPU | Media | Alto | MMCSS, sin bloqueos, prueba con carga |
| 9 | SmartScreen o Smart App Control frenan el instalador | Alta | Medio | Firma antes de publicar (sección 13) |
| 10 | VB-CABLE cambia de condiciones o desaparece | Baja | Alto | `SalidaAOtros` está separada |
| 11 | Dependencias que cambian su API (`rubato`, `wasapi`) | Media | Bajo | `Cargo.lock` en el repositorio; actualizar a propósito |

---

## 12. Pruebas

**Automáticas, sin tarjeta de sonido** (`cargo test`)

- Mezclador: suma correcta, ganancias independientes, cortar todo termina en silencio sin salto brusco.
- Limitador: ninguna muestra supera el techo con ruido, impulsos y 32 voces al máximo.
- Deriva: relojes simulados a ±200 ppm durante una hora virtual; la cola no se vacía ni desborda.
- Normalización: clips fuertes y suaves acaban a ±1 LU; clip de 100 ms; silencio total sin dividir entre cero.
- Anillo de 10 s: orden correcto al dar la vuelta, huecos con silencio, guardar antes de llenarse.
- Biblioteca: JSON dañado, cierre a mitad de escritura, WAV perdido, versión futura.
- Importación: un archivo de cada formato, uno truncado y uno falso con extensión `.mp3`.
- Tiempo real: comprobación de que el mezclador no reserva memoria.

**Con dispositivos reales** (en este PC, con VB-CABLE). Una herramienta reproduce tonos conocidos por el motor, graba CABLE Output y comprueba tono, nivel y ausencia de cortes.

**Latencia medida:** se graban a la vez el micrófono directo y CABLE Output, se da una palmada y se compara el desfase.

**Manuales, antes de cada versión**

| Prueba | Casos |
|---|---|
| Voz | Discord con cada modo de supresión de ruido; chat propio de un juego |
| Juegos | Ventana, sin bordes y exclusiva; normal y como administrador |
| Dispositivos | Desenchufar el micrófono USB sonando; cambiar salida; suspender y despertar |
| Resistencia | 2 horas de partida sin cortes ni memoria creciente |

---

## 13. Empaquetado e instalación

- **Instalador NSIS** de Tauri, para el usuario actual: no pide administrador y se instala en `%LOCALAPPDATA%`. [V: [Tauri](https://v2.tauri.app/distribute/windows-installer/)] Idioma español.
- **WebView2:** modo por defecto (`downloadBootstrapper`), que no añade tamaño; Windows 11 ya lo trae. [V: misma fuente]
- **Firma:** sin ella, Windows puede avisar al descargar, y con Smart App Control activo una app desconocida sin firmar se bloquea. Un certificado EV ya no da reputación inmediata desde 2024, así que no compensa pagarlo solo para la app. [V: [Tauri](https://v2.tauri.app/distribute/sign/windows/)]
  - Uso propio y amigos: sin firma, explicando el aviso.
  - Publicación: certificado OV o Azure Artifact Signing. Comparar precio y requisitos del país en ese momento.
- **Actualizaciones:** manuales al principio. Un actualizador automático solo si hay usuarios fuera del círculo cercano.
- **Al desinstalar:** se quitan app e inicio con Windows, se conserva la biblioteca y se recuerda devolver el micrófono original en Discord. VB-CABLE no se toca.
- **Licencias de terceros:** archivo generado e incluido en la app.

---

## 14. Fases

Van en orden y cada una termina en algo que se puede probar. No se dan plazos: después de la fase 0 habrá datos para estimar.

### Fase 0: demostrar lo difícil

Programa de consola, sin interfaz.

**Entregables**
- `mezcla`: micrófono + un WAV hacia CABLE Input y el WAV a los auriculares.
- `captura`: guarda los últimos 10 s del PC excluyéndose a sí mismo.
- `atajo`: registra teclas y muestra cuándo se pulsan y se sueltan.
- Notas con los resultados y las suposiciones [S] corregidas en este plan.

**Se acepta si**
- [x] Un amigo en Discord oye voz y sonido a la vez, con claridad. (21-12-2026, confirmado por el usuario)
- [ ] Probado en el chat de voz de al menos un juego y anotado el resultado (deseable: si falla, no frena la fase).
- [ ] 30 minutos seguidos sin cortes y con la cola del micrófono estable.
- [ ] Latencia micrófono → CABLE Output medida y **≤ 150 ms**, con o sin ajustar VB-CABLE.
- [ ] Probado con cada modo de supresión de ruido de Discord y anotado cuál funciona.
- [ ] La captura contiene música y Discord, y **no** los sonidos del propio programa.
- [ ] Atajos anotados en al menos dos juegos: con Shift pulsado, sin bordes, exclusiva y como administrador.

**Resultados (21-12-2026, `fase0/`, medidos en este PC)**
- Mezcla hacia el cable: tono de 10 s completo, sin tramos cortados; voz con 0 cortes y 0 descartes.
- Latencia micrófono → CABLE Output: **112 a 119 ms** en 4 medidas, con VB-CABLE de fábrica. Discord añade la suya.
- Corrección de deriva: 58 a 184 ppm, cola estable en 19-20 ms.
- Loopback en modo exclusión: no contiene los sonidos propios y sí los de otro proceso. Excluye también a los procesos hijos.
- `RegisterHotKey`: F13 simulada detecta pulsar y soltar. Falta probar en juegos.
- Uso real: 1 corte de voz en unos 16 minutos, causa sin confirmar (cerca del inicio de una compilación).
- Pendiente, con el usuario: 30 minutos seguidos, atajos en juegos, modos de supresión de ruido y chat de voz de un juego.

**Si falla:** se prueba otro cable virtual o se adelanta el estudio del APO. No se empieza la interfaz.

### Fase 1: motor de audio

**Entregables:** `crates/motor` con voces, dos salidas, limitador, deriva, normalización, importación, `SalidaAOtros` y recuperación de dispositivos.

**Se acepta si**
- [x] Pasan todas las pruebas automáticas de audio de la sección 12.
- [ ] Desenchufar y enchufar el micrófono USB: los sonidos no paran y la voz vuelve en menos de 3 s.
- [x] 32 voces a la vez con menos de 3 % de CPU total. (La mezcla usa menos del 3 % de un solo núcleo.)
- [x] El motor funciona con la salida de prueba, sin VB-CABLE instalado.

**Estado (21-12-2026):** motor escrito. `verificar`, con el cable real: tono de 6 s sin pérdidas, voz sin cortes, y 60 ms perdidos al reabrir los dispositivos. Falta desenchufar el USB con `consola`; ambos son ejemplos de `crates/motor`.

**Cambios respecto del diseño:** cada hilo de audio reabre su propio dispositivo, en vez de hacerlo un hilo `control`; un hilo `vigilante` solo le dice cuál usar. Si el micrófono elegido falta, no se pasa a otro. Los auriculares sí pasan a la salida predeterminada.

### Fase 2: la botonera

**Entregables:** ventana principal con el diseño de 3.2 y 3.6, arrastrar y soltar, categorías, volúmenes, cortar todo, guardado y bandeja.

**Se acepta si**
- [ ] Arrastrar 20 audios mezclados crea sus botones; uno dañado da error sin frenar al resto. (La importación pasa con 20 archivos; falta soltarlos con el ratón.)
- [x] Cerrar de golpe y reabrir conserva sonidos y ajustes.
- [ ] "Para mí" a cero no cambia lo que oyen los demás, y al revés.
- [ ] Un clip muy bajo y otro muy alto suenan parejos.
- [x] En la bandeja: menos de 1 % de CPU, con la memoria medida y anotada.

**Estado (21-12-2026):** ventana en `ui/`, app en `src-tauri/`. En la bandeja: 0,03 % de CPU y 161 MB de memoria privada (7 MB propios; el resto es WebView2), medido 20 s con la versión de depuración. Falta oír los volúmenes y el nivelado con sonidos reales.

### Fase 3: atajos y primer arranque

**Entregables:** asignación de atajos con detección de conflictos, asistente completo, estados y avisos.

**Se acepta si**
- [ ] Un sonido se dispara dentro del juego y tarda ≤ 50 ms en oírse en los auriculares.
- [x] Un atajo ocupado se rechaza con un mensaje claro.
- [ ] Una persona que no conoce el proyecto, con un PC sin VB-CABLE, termina el asistente **sin ayuda**.
- [x] La prueba completa detecta voz ausente, sonido ausente y todo correcto. (Con el cable real, 4 de 4 campanas; las ausencias, con audio sintético.)

**Estado (21-12-2026):** atajos modificables por sonido, para cortar todo y para guardar lo último. Ninguno viene asignado, para no quitarle teclas a otro programa. Se rechazan los ya usados, los que escriben símbolos con AltGr y las teclas sueltas de escribir. Si otro programa toma uno antes de abrir, el botón dice «Atajo ocupado». La guía tiene 5 pasos en vez de 7: el aviso del altavoz va con los audífonos, y la captura se explica al activarla. Falta que la pruebe alguien sin VB-CABLE, y los atajos en juegos. Con Mayús o Ctrl pulsados, un atajo simple no se dispara: sin resolver.

### Fase 4: guardar lo último → **MVP 0.1**

**Entregables:** captura con permiso e indicadores, botón y atajo, e instalador sin firma para amigos.

**Se acepta si**
- [x] Pulsar el atajo crea un botón con los últimos 10 s en menos de 1 s.
- [x] Con la captura apagada no existe ningún flujo de loopback abierto.
- [x] No se escribe audio en disco sin pulsar la tecla. (Por diseño: la captura no recibe ninguna ruta.)
- [ ] 2 horas de partida real con amigos, sin cortes ni memoria creciente.

**Estado (21-12-2026):** captura en `crates/motor/src/captura.rs`; se activa con una explicación previa y se apaga desde Ajustes o la bandeja. En la bandeja, con ella activa: 0,09 % de CPU y 185 MB (16 MB propios). Instalador NSIS sin firma con `npm run instalador`. Faltan las 2 horas de partida real.

### Fase 5: recorte

**Entregables:** editor con forma de onda, escucha y ajuste fino con teclado.

**Se acepta si**
- [ ] Se recorta una captura y suena exactamente el tramo elegido, sin chasquidos en los bordes.
- [ ] Reabrir el recorte permite recuperar el audio completo.
- [ ] Un audio de 5 minutos muestra su onda en menos de 1 s.

### Fase 6: rueda

Empieza con una prueba corta de la ventana encima de un juego. Si no convence, se replantea antes de pulirla.

**Se acepta si**
- [ ] Aparece en menos de 100 ms en un juego sin bordes y no le quita el foco.
- [ ] Soltar reproduce el hueco apuntado; soltar en el centro no hace nada.
- [ ] Con un juego como administrador o en exclusiva, funciona o explica por qué no.

### Versión 0.6 (22-12-2026)

VB-CABLE dentro del instalador; sonidos cargados al abrir; reserva de voz que crece 10 ms por corte, de 20 a 50 ms; la ventana recibe solo lo que cambia; audios de Discord en binario y tres descargas a la vez; actualizaciones firmadas desde Ajustes.

- [x] Una actualización alterada se rechaza y una bien firmada lanza su instalador. (Con un instalador de mentira.)
- [ ] Instalar VB-CABLE desde la guía en un Windows sin él.
- [ ] Actualizar de verdad de una versión publicada a la siguiente.

### Versión 0.7 (22-12-2026)

Más usados, efectos por sonido (tono y velocidad por separado con WSOLA, eco y saturado) y mando desde el celular.

El mando es un servidor web propio y mínimo (`celular.rs`), apagado por defecto, en el puerto 48770. La página es pública; tocar o ver sonidos exige una clave al azar que va en el código QR, tras el `#`, y viaja en una cabecera propia: así otra web no puede usarla. Solo acepta direcciones de red local. Va por HTTP sin cifrar: quien espíe el wifi puede ver la clave y tocar sonidos, nada más.

- [x] Sin clave, o con una anterior, no se ve ni se toca nada; apagar cierra el puerto.
- [x] El tono y la velocidad no se afectan entre sí, medido con tonos puros.
- [ ] Un celular de verdad, con el firewall de Windows.
- [ ] Los efectos, de oído y con sonidos reales.

### Versión 0.7.1 (22-12-2026)

Dos sonidos del usuario no llegaban enteros a Discord. Sus archivos son idénticos a los originales. Krisp (`full_NC`) y su detector de voz estaban activos esa tarde. RNNoise, un filtro del mismo tipo, apaga uno de ellos justo a la mitad, como lo describió el usuario; el otro, casi todo bajo 200 Hz, lo deja pasar. No hay forma fiable de que un filtro así respete los sonidos ya mezclados: por eso Quipboard limpia la voz antes de sumarlos (`nnnoiseless`, 10 ms de retraso, 0,4 % de un núcleo) y Discord queda sin filtros.

- [x] Voz sintética con ruido grave: el ruido baja unos 37 dB y la voz queda igual. Con siseo blanco baja solo de 3 a 14 dB.
- [ ] Con el micrófono del usuario y sin filtros en Discord.

### Fase 7: versión 1.0

**Entregables:** instalador firmado, licencias, guía de uso y nombre definitivo comprobado.

**Se acepta si**
- [ ] Instalar, usar, actualizar y desinstalar en un Windows 11 limpio conserva la biblioteca.
- [ ] Toda la matriz manual de la sección 12 está hecha y anotada.
- [ ] Todo se puede usar solo con teclado y el contraste está medido.

---

## 15. Qué hay que tener instalado

Comprobado en este PC el 21-12-2026:

| Herramienta | Estado | Qué hacer |
|---|---|---|
| Rust (MSVC, 64 bits) | 1.100.1, listo | Nada. Los plugins de Tauri piden hasta 1.94 |
| Node.js / npm | 26.8.1 / 11.12.1, listo | Nada |
| Git | 2.51.0, listo | Nada |
| WebView2 | 159.0, listo | Nada |
| Herramientas de C++ de Microsoft + SDK de Windows | Build Tools 2022 17.14, listo; Rust compila | Nada. [Tauri las exige](https://v2.tauri.app/start/prerequisites/) |
| VB-CABLE | Driver Pack 46, listo | Nada |
| Discord y un segundo participante | Sin comprobar | Necesarios en la fase 0 |

**Más adelante:** certificado de firma (fase 7). WDK y Visual Studio completo solo para el APO.

---

## 16. Preguntas abiertas

**Antes de la fase 0**
1. ¿Qué juegos usas más, y alguno se ejecuta como administrador o tiene anti-cheat estricto? Con eso se elige dónde probar.
2. ~~¿Discord, chat del juego o ambos?~~ **Respondida:** sobre todo Discord; el chat del juego también, si se puede. Falta saber: ¿pulsar para hablar o voz abierta?

**Antes de la fase 2**
3. ~~¿Es para amigos, gratis para todos o de pago?~~ **Respondida:** código abierto (MIT) en GitHub.
4. ~~¿Convence la dirección visual de caja de ritmos?~~ **Respondida:** sí.

**Antes de la fase 4**
5. ¿Bastan 10 s fijos o quieres elegir, por ejemplo, 10/20/30? El plan asume 10.
6. ¿Te sirve que la captura venga apagada hasta que la actives?

**Sin prisa**
7. ¿Quieres que la app mantenga por ti la tecla de pulsar para hablar? Es cómodo, pero simula teclado y puede ser delicado con anti-cheat.
8. ~~Opus.~~ Hecho en Rust, sin C. Las notas de voz de WhatsApp deberían servir, pero no se han probado. [S]
9. ~~Nombre.~~ **Quipboard**, de *quip* (ocurrencia) y *clipboard* (portapapeles). Una búsqueda web y en GitHub no encontró otra app con ese nombre (sí un repositorio personal sin actividad); falta mirar el registro de marcas.

---

## 17. Ruta futura: APO propio

**Qué es.** Un APO es un efecto de audio que Windows carga dentro de su propio motor. Puesto en tu micrófono, sumaría los sonidos sin cable ni cambiar nada en Discord. Es una biblioteca COM que corre en modo usuario. [V: [Microsoft](https://learn.microsoft.com/en-us/windows-hardware/drivers/audio/implementing-audio-processing-objects)]

### Lo verificado

1. **Está pensado para fabricantes de hardware.** Desde Windows 10 1809, el modelo por componentes instala el APO como hijo del dispositivo de audio, y "cada controlador debe registrar los suyos"; no se registra uno global para varios. [V: misma página] Un tercero que quiera ponerse sobre cualquier micrófono USB **va contra el modelo previsto**. Es un obstáculo tan grande como la firma.

2. **`DisableProtectedAudioDG`.** Microsoft lo menciona como una **clave de prueba**: un APO con manifiesto incrustado puede funcionar con el valor en 1 y dejar de cargar al quitarlo, aunque esté firmado por WHQL. [V: misma página]
   - Equalizer APO documenta el efecto: con `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Audio\DisableProtectedAudioDG = 1` se desactiva la comprobación de firma y se cargan APO sin firmar. Advierte que las apps que exigen una ruta de audio segura pueden cambiar de comportamiento o **negarse a sonar**. [V: [documentación de Equalizer APO](https://sourceforge.net/p/equalizerapo/wiki/Developer%20documentation/), fuente de terceros]
   - **Decisión:** solo en una máquina de desarrollo. Quipboard no lo activará en PCs de usuarios, porque debilita la protección de todo el sistema.

3. **Firma.** Un APO mal firmado puede no cargar cuando hay contenido protegido. [V: página de Microsoft del punto 1]
   - La firma por **atestación** exige certificado EV y cuenta en el programa de hardware, admite controladores en modo usuario y procesa el nivel `PeTrust`. [V: [opciones de firma](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings)]
   - Microsoft la describe hoy "solo para pruebas" y no la publica al público por Windows Update, aunque su tabla indica que Windows 10 la acepta. [V: misma página]
   - La vía recomendada es superar las pruebas **HLK**. [V: misma página]

4. **Tiempo real.** El código no puede bloquear, usar memoria paginable ni añadir mucha latencia. [V: página del punto 1]

5. **Fallos.** Tras 10 errores seguidos, Windows desactiva los efectos de ese dispositivo. [V: misma página] Un fallo nuestro podría dejar al usuario sin las mejoras de su fabricante.

### Visto el 22-12-2026

- [Hush](https://github.com/exelaguilar/hush) (Rust, MIT) y [opensoundboard](https://github.com/kafuexe/opensoundboard) (GPL-3.0: no copiar código) ponen un APO sin firmar sobre micrófonos ajenos y no mencionan `DisableProtectedAudioDG`. El segundo afirma que Windows 11 25H2 lo carga. Falta comprobarlo aquí. [S]
- Las apps que capturan en modo directo se saltan el APO. El Discord del usuario tiene activa una opción que parece hacerlo. [S]
- Un controlador propio queda descartado por ahora: desde la segunda mitad de 2027 Microsoft exige HLK y WHCP a los controladores nuevos. [V: [Microsoft](https://techcommunity.microsoft.com/blog/hardware-dev-center/driver-certification-requirements-are-changing-attestation-signing-for-testing-w/4583417)]

### Lo que no está confirmado

- Si una firma por atestación basta hoy para que un APO de terceros cargue en cualquier Windows 11 con el audio protegido activo.
- Cómo reaccionan los anti-cheat ante un APO ajeno.
- Cómo comunicar app y APO: probablemente memoria compartida entre sesiones, con permisos estrictos. [S]

### Camino propuesto

| Paso | Qué | Condición para seguir |
|---|---|---|
| A | Terminar la 1.0 y ver si el cable molesta de verdad | Hay usuarios que abandonan por el cable |
| B | Prototipo con el ejemplo [SYSVAD/SwapAPO](https://github.com/Microsoft/Windows-driver-samples/tree/main/audio/sysvad) en una máquina virtual o PC de pruebas | Suma un tono al micrófono sin cortes |
| C | Consultar a Microsoft la firma y la instalación sobre micrófonos ajenos | Existe una vía legítima **sin** `DisableProtectedAudioDG` |
| D | Presupuestar certificado EV, cuenta de hardware y HLK | El coste compensa |
| E | Escribir `SalidaApo` detrás de `SalidaAOtros`, manteniendo el cable como opción | Pruebas de las secciones 8 y 12 |

**Alternativa que conviene comparar en C:** un controlador de audio virtual propio, es decir, tu propio "cable". Encaja mejor con el modelo de Windows porque el dispositivo sería tuyo, pero implica código en el núcleo y también firma. El usuario seguiría eligiendo un micrófono, ahora llamado "Quipboard".

---

### Discord: lo comprobado el 21-12-2026

- [V] Con una cuenta normal, sin Nitro y sin entrar a un canal de voz, el cliente puede pedir los sonidos de todos los servidores a la vez (respondieron 98 de 98).
- [V] Los audios se bajan sin sesión de `cdn.discordapp.com/soundboard-sounds/{número}`, y ese servidor permite la descarga desde la ventana de la app. De 15 revisados, 7 eran Opus.
- La lista la copia un plugin de Vencord en un repositorio aparte (GPL-3.0). Quipboard nunca recibe la sesión de Discord.

## 18. Siguiente paso

1. Responder las preguntas 1 y 2.
2. Completar las pruebas de la fase 0 que necesitan a otra persona o un juego.
