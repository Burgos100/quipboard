#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod biblioteca;
mod rueda;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use biblioteca::{
    Ajustes, Atajo, Biblioteca, Cambios, Categoria, DeDiscord, Preparado, Recorte, Repetir, Res, Sonido, decodificar, leer_sonido,
    onda, preparar, recorte_valido,
};
use motor::captura::Captura;
use motor::importar::{db_a_lineal, ganancia_de};
use motor::mezclador::Sonido as Audio;
use motor::prueba::{self, campana};
use motor::salida::{EstadoSalida, Monitor, SalidaCable};
use motor::{AlRepetir, Motor, dispositivos, iniciar_com};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use uuid::Uuid;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Memoria máxima para sonidos ya leídos.
const CACHE: usize = 64 * 1024 * 1024;

/// Nadie suelta una tecla tan rápido: Windows está ocultando el teclado.
const IMPOSIBLE: Duration = Duration::from_millis(15);

struct Quipboard {
    motor: Mutex<Motor>,
    biblioteca: Mutex<Biblioteca>,
    /// Del menos al más reciente.
    cache: Mutex<Vec<Arc<Audio>>>,
    captura: Mutex<Option<Captura>>,
    /// Atajos asignados que otro programa tiene tomados.
    ocupados: Mutex<Vec<String>>,
    /// Un registro de atajos a la vez. El hilo de la ventana nunca debe esperarlo: registrar lo usa.
    registro: Mutex<()>,
    /// Teclas de atajo que siguen apretadas, y desde cuándo.
    pulsadas: Mutex<HashMap<u32, Instant>>,
    /// Lo grabado en la prueba de la guía, para poder escucharlo.
    grabacion: Mutex<Option<Arc<Audio>>>,
}

/// Opción de la bandeja que solo se puede usar con la captura activa.
struct PausarCaptura(MenuItem<Wry>);

/// Un pánico en otra orden no debe dejar la app muda para siempre.
fn tomar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- Lo que ve la ventana ----------

#[derive(Serialize)]
struct SonidoVista {
    #[serde(flatten)]
    sonido: Sonido,
    perdido: bool,
}

#[derive(Serialize)]
struct Vista {
    sonidos: Vec<SonidoVista>,
    categorias: Vec<Categoria>,
    ajustes: Ajustes,
    aviso: Option<String>,
    ocupados: Vec<String>,
}

#[derive(Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Estado {
    EnVivo,
    SinCable,
    SinMicrofono,
    SinAuriculares,
    Error,
}

#[derive(Clone, Serialize)]
struct Suena {
    id: Uuid,
    /// Cero si se detuvo.
    ms: u32,
}

#[derive(Serialize)]
struct Dispositivo {
    id: String,
    nombre: String,
}

#[derive(Serialize)]
struct Fallo {
    archivo: String,
    motivo: String,
}

fn vista(b: &Biblioteca, ocupados: Vec<String>) -> Vista {
    let sonidos = b
        .sonidos()
        .iter()
        .map(|s| SonidoVista { sonido: s.clone(), perdido: !b.ruta(s.id).exists() })
        .collect();
    Vista {
        sonidos,
        categorias: b.categorias().to_vec(),
        ajustes: b.ajustes.clone(),
        aviso: b.aviso.clone(),
        ocupados,
    }
}

fn estado_de(m: &Motor) -> Estado {
    match m.estado_para_los_demas() {
        EstadoSalida::SinDispositivo => Estado::SinCable,
        EstadoSalida::SinMicrofono => Estado::SinMicrofono,
        EstadoSalida::Error => Estado::Error,
        EstadoSalida::Activa => match m.monitor().map(Monitor::estado) {
            Some(EstadoSalida::Activa) | None => Estado::EnVivo,
            _ => Estado::SinAuriculares,
        },
    }
}

/// El oído percibe el volumen de forma parecida al cuadrado de la posición del deslizador.
fn aplicar_volumenes(m: &Motor, a: &Ajustes) {
    m.volumen_para_mi(a.volumen_mi.powi(2));
    m.volumen_para_los_demas(a.volumen_demas.powi(2));
}

// ---------- Órdenes ----------
// `async` las saca del hilo de la ventana, que así nunca espera al disco.

#[tauri::command(async)]
fn abrir_biblioteca(app: State<Quipboard>) -> Vista {
    let ocupados = tomar(&app.ocupados).clone();
    vista(&tomar(&app.biblioteca), ocupados)
}

#[tauri::command(async)]
fn estado(app: State<Quipboard>) -> Estado {
    estado_de(&tomar(&app.motor))
}

/// Pico de voz desde la última consulta, de 0 a 1.
#[tauri::command(async)]
fn nivel_microfono(app: State<Quipboard>) -> f32 {
    tomar(&app.motor).nivel_microfono()
}

#[tauri::command(async)]
fn sonar(ventana: AppHandle, id: Uuid) -> Res<()> {
    reproducir(&ventana, id)
}

fn reproducir(ventana: &AppHandle, id: Uuid) -> Res<()> {
    let app = ventana.state::<Quipboard>();
    let (datos, ruta) = {
        let b = tomar(&app.biblioteca);
        (b.sonido(id)?.clone(), b.ruta(id))
    };
    let audio = cargar(&mut tomar(&app.cache), &datos, &ruta)?;
    let repetir = match datos.al_repetir {
        Repetir::Reiniciar => AlRepetir::Reiniciar,
        Repetir::Superponer => AlRepetir::Superponer,
        Repetir::Detener => AlRepetir::Detener,
    };
    let mut motor = tomar(&app.motor);
    motor.sonar(&audio, repetir);
    let ms = if motor.progreso(id.as_u128()).is_some() { datos.suena_ms() } else { 0 };
    let _ = ventana.emit("suena", Suena { id, ms });
    Ok(())
}

fn cargar(cache: &mut Vec<Arc<Audio>>, s: &Sonido, ruta: &Path) -> Res<Arc<Audio>> {
    if let Some(i) = cache.iter().position(|a| a.id == s.id.as_u128()) {
        let audio = cache.remove(i);
        cache.push(audio.clone());
        return Ok(audio);
    }
    let normalizacion = if s.normalizar { s.ganancia_normalizacion_db } else { 0.0 };
    let audio = Arc::new(Audio {
        id: s.id.as_u128(),
        muestras: leer_sonido(ruta, s.recorte)?,
        ganancia: db_a_lineal(normalizacion + s.volumen_db),
    });
    cache.push(audio.clone());
    let mut total: usize = cache.iter().map(|a| a.muestras.len() * 2).sum();
    while total > CACHE && cache.len() > 1 {
        total -= cache.remove(0).muestras.len() * 2;
    }
    Ok(audio)
}

/// Vista previa: solo en tus audífonos. Una nueva reemplaza a la anterior.
fn oir(app: &Quipboard, muestras: Vec<i16>, ganancia: f32) {
    let mut motor = tomar(&app.motor);
    motor.detener(0);
    motor.sonar_para_mi(&Arc::new(Audio { id: 0, muestras, ganancia }));
}

#[tauri::command(async)]
fn oir_para_mi(app: State<Quipboard>, id: Uuid) -> Res<()> {
    let (datos, ruta) = {
        let b = tomar(&app.biblioteca);
        (b.sonido(id)?.clone(), b.ruta(id))
    };
    let audio = cargar(&mut tomar(&app.cache), &datos, &ruta)?;
    oir(&app, audio.muestras.clone(), audio.ganancia);
    Ok(())
}

#[tauri::command(async)]
fn onda_de(app: State<Quipboard>, id: Uuid, columnas: usize) -> Res<Vec<u8>> {
    let ruta = tomar(&app.biblioteca).ruta(id);
    onda(&ruta, columnas.clamp(1, 2_000))
}

/// Un recorte que todavía no se guarda, tal como quedaría.
#[tauri::command(async)]
fn oir_recorte(app: State<Quipboard>, id: Uuid, recorte: Recorte) -> Res<()> {
    let (s, ruta) = {
        let b = tomar(&app.biblioteca);
        (b.sonido(id)?.clone(), b.ruta(id))
    };
    let muestras = leer_sonido(&ruta, recorte_valido(Some(recorte), s.duracion_ms))?;
    let pareja = if s.normalizar { ganancia_de(&muestras).map_err(|e| e.to_string())? } else { 0.0 };
    oir(&app, muestras, db_a_lineal(pareja + s.volumen_db));
    Ok(())
}

#[tauri::command(async)]
fn dejar_de_oir(app: State<Quipboard>) {
    tomar(&app.motor).detener(0);
}

// La ventana descarga el audio: solo tiene permiso para conectarse al servidor de audios de Discord.
#[tauri::command(async)]
fn oir_de_discord(app: State<Quipboard>, datos: Vec<u8>) -> Res<()> {
    let audio = decodificar(datos)?;
    oir(&app, audio.muestras, db_a_lineal(audio.ganancia_db));
    Ok(())
}

#[tauri::command(async)]
fn agregar_de_discord(app: State<Quipboard>, sonido: DeDiscord, datos: Vec<u8>) -> Res<()> {
    let nuevo = Preparado::new(&sonido.nombre, decodificar(datos)?);
    tomar(&app.biblioteca).agregar_de_discord(nuevo, sonido).map(|_| ())
}

fn cortar(app: &AppHandle) {
    tomar(&app.state::<Quipboard>().motor).cortar_todo();
    let _ = app.emit("corte", ());
}

#[tauri::command(async)]
fn cortar_todo(ventana: AppHandle) {
    cortar(&ventana);
}

/// Los que fallan se informan sin frenar a los demás.
#[tauri::command(async)]
fn importar(app: State<Quipboard>, rutas: Vec<PathBuf>, categoria: Option<Uuid>) -> Vec<Fallo> {
    let mut fallos = Vec::new();
    for ruta in rutas {
        let r = if ruta.is_dir() {
            Err("Es una carpeta. Suelta los archivos que tiene dentro.".into())
        } else {
            preparar(&ruta).and_then(|p| tomar(&app.biblioteca).agregar(p, categoria).map(|_| ()))
        };
        if let Err(motivo) = r {
            let archivo = ruta.file_name().unwrap_or_default().to_string_lossy().into_owned();
            fallos.push(Fallo { archivo, motivo });
        }
    }
    fallos
}

#[tauri::command(async)]
fn editar_sonido(ventana: AppHandle, app: State<Quipboard>, id: Uuid, cambios: Cambios) -> Res<()> {
    tomar(&app.biblioteca).editar(id, cambios)?;
    // La ganancia va dentro del sonido cargado.
    tomar(&app.cache).retain(|a| a.id != id.as_u128());
    registrar_atajos(&ventana);
    Ok(())
}

#[tauri::command(async)]
fn eliminar_sonido(ventana: AppHandle, app: State<Quipboard>, id: Uuid) -> Res<()> {
    let archivo = tomar(&app.biblioteca).quitar(id)?;
    registrar_atajos(&ventana);
    tomar(&app.motor).detener(id.as_u128());
    tomar(&app.cache).retain(|a| a.id != id.as_u128());
    match archivo {
        Some(a) if !a_la_papelera(&a) => {
            Err("Se quitó el sonido, pero su archivo no pudo ir a la Papelera.".into())
        }
        _ => Ok(()),
    }
}

fn a_la_papelera(ruta: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::Shell::{
        FO_DELETE, FOF_ALLOWUNDO, FOF_NO_UI, SHFILEOPSTRUCTW, SHFileOperationW,
    };
    // La lista de rutas termina en doble cero.
    let lista: Vec<u16> = ruta.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(lista.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NO_UI).0 as u16,
        ..Default::default()
    };
    // SAFETY: `lista` vive hasta que la llamada termina.
    unsafe { SHFileOperationW(&mut op) == 0 }
}

#[tauri::command(async)]
fn crear_categoria(app: State<Quipboard>, nombre: String) -> Res<Uuid> {
    tomar(&app.biblioteca).crear_categoria(&nombre)
}

#[tauri::command(async)]
fn renombrar_categoria(app: State<Quipboard>, id: Uuid, nombre: String) -> Res<()> {
    tomar(&app.biblioteca).renombrar_categoria(id, &nombre)
}

#[tauri::command(async)]
fn eliminar_categoria(app: State<Quipboard>, id: Uuid) -> Res<()> {
    tomar(&app.biblioteca).quitar_categoria(id)
}

/// `guardar` es falso mientras se arrastra el deslizador.
#[tauri::command(async)]
fn volumenes(app: State<Quipboard>, mi: f32, demas: f32, guardar: bool) -> Res<()> {
    let mut b = tomar(&app.biblioteca);
    b.ajustes.volumen_mi = mi.clamp(0.0, 1.0);
    b.ajustes.volumen_demas = demas.clamp(0.0, 1.0);
    aplicar_volumenes(&tomar(&app.motor), &b.ajustes);
    if guardar { b.guardar_ajustes() } else { Ok(()) }
}

#[tauri::command(async)]
fn listar_dispositivos() -> Res<(Vec<Dispositivo>, Vec<Dispositivo>)> {
    let _ = iniciar_com();
    let pasar = |r: motor::Res<Vec<dispositivos::Dispositivo>>| -> Res<Vec<Dispositivo>> {
        let lista = r.map_err(|e| format!("Windows no entregó los dispositivos: {e}"))?;
        Ok(lista.into_iter().map(|d| Dispositivo { id: d.id, nombre: d.nombre }).collect())
    };
    Ok((pasar(dispositivos::microfonos())?, pasar(dispositivos::auriculares())?))
}

#[tauri::command(async)]
fn elegir_dispositivos(
    ventana: AppHandle,
    app: State<Quipboard>,
    microfono: Option<String>,
    auriculares: Option<String>,
) -> Res<()> {
    let mut b = tomar(&app.biblioteca);
    let mut m = tomar(&app.motor);
    m.elegir_microfono(microfono.clone());
    m.elegir_auriculares(auriculares.clone());
    b.ajustes.microfono = microfono;
    b.ajustes.auriculares = auriculares;
    let _ = ventana.emit("cambio", ());
    b.guardar_ajustes()
}

/// El usuario ya leyó que la app sigue abierta en la bandeja.
#[tauri::command(async)]
fn ocultar(ventana: tauri::WebviewWindow, app: State<Quipboard>) -> Res<()> {
    let _ = ventana.hide();
    let mut b = tomar(&app.biblioteca);
    b.ajustes.bandeja_explicada = true;
    b.guardar_ajustes()
}

// ---------- Atajos ----------

/// Deja registrados exactamente los atajos guardados.
fn registrar_atajos(app: &AppHandle) {
    let q = app.state::<Quipboard>();
    let _uno = tomar(&q.registro);
    let con_rueda = tomar(&q.biblioteca).ajustes.atajo_rueda.is_some();
    if let Err(e) = rueda::preparar(app, con_rueda) {
        let _ = app.emit("aviso", format!("No se pudo preparar la rueda: {e}"));
    }
    let atajos = tomar(&q.biblioteca).atajos();
    let teclas = app.global_shortcut();
    let _ = teclas.unregister_all();
    let ocupados =
        atajos.into_iter().map(|a| a.atajo).filter(|a| teclas.register(a.as_str()).is_err());
    let ocupados = ocupados.collect();
    *tomar(&q.ocupados) = ocupados;
    let _ = app.emit("cambio", ());
}

/// Mientras se graba un atajo nuevo, los actuales se sueltan: si no, Windows no los entrega.
#[tauri::command(async)]
fn grabar_atajo(app: AppHandle, activo: bool) {
    if activo {
        let q = app.state::<Quipboard>();
        let _uno = tomar(&q.registro);
        let _ = app.global_shortcut().unregister_all();
        // Sin registro no llega el aviso de que se soltaron.
        tomar(&q.pulsadas).clear();
    } else {
        registrar_atajos(&app);
    }
}

/// Se llama durante la grabación. `clave` es de quien será el atajo.
#[tauri::command(async)]
fn probar_atajo(app: AppHandle, atajo: String, clave: String) -> Res<()> {
    let q = app.state::<Quipboard>();
    let _uno = tomar(&q.registro);
    let atajos = tomar(&q.biblioteca).atajos();
    if let Some(otro) = atajos.iter().find(|a| a.atajo == atajo && a.clave != clave) {
        return Err(format!("Ya lo usa «{}». Prueba con otra combinación.", otro.nombre));
    }
    let teclas = app.global_shortcut();
    teclas
        .register(atajo.as_str())
        .map_err(|_| "Otro programa ya usa esa combinación. Prueba con otra.")?;
    let _ = teclas.unregister(atajo.as_str());
    Ok(())
}

#[tauri::command(async)]
fn atajos_generales(
    app: AppHandle,
    cortar: Option<String>,
    guardar: Option<String>,
    rueda: Option<String>,
) -> Res<()> {
    {
        let q = app.state::<Quipboard>();
        let mut b = tomar(&q.biblioteca);
        b.ajustes.atajo_cortar = cortar;
        b.ajustes.atajo_guardar = guardar;
        b.ajustes.atajo_rueda = rueda;
        b.guardar_ajustes()?;
    }
    registrar_atajos(&app);
    Ok(())
}

fn atajo_de(app: &AppHandle, tecla: Shortcut) -> Option<Atajo> {
    let atajos = tomar(&app.state::<Quipboard>().biblioteca).atajos();
    atajos.into_iter().find(|a| a.atajo.parse().is_ok_and(|t: Shortcut| t == tecla))
}

/// Con un programa de administrador delante, Windows no deja saber si la tecla sigue apretada. Los
/// demás atajos no lo necesitan.
fn explicar_bloqueo(app: &AppHandle, tecla: Shortcut) {
    if atajo_de(app, tecla).is_some_and(|a| a.clave == "rueda") {
        let _ = app.emit(
            "aviso",
            "La rueda no pudo abrirse sobre un juego o programa abierto como administrador. Para usarla ahí, \
             sal de Quipboard desde su icono junto al reloj y ábrela con clic derecho, «Ejecutar como administrador».",
        );
    }
}

fn al_pulsar(app: &AppHandle, tecla: Shortcut) {
    let Some(a) = atajo_de(app, tecla) else { return };
    let r = match a.clave.as_str() {
        "cortar" => {
            cortar(app);
            Ok(())
        }
        "guardar" => guardar_lo_ultimo(app),
        "rueda" => usar_rueda(app, tecla.id()),
        id => id.parse().map_err(|_| String::new()).and_then(|id| reproducir(app, id)),
    };
    if let Err(e) = r {
        let _ = app.emit("aviso", e);
    }
}

fn usar_rueda(app: &AppHandle, tecla: u32) -> Res<()> {
    let q = app.state::<Quipboard>();
    let huecos = rueda::huecos(&tomar(&q.biblioteca));
    let elegido = rueda::elegir(app, || tomar(&q.pulsadas).contains_key(&tecla))?;
    elegido.and_then(|i| huecos.get(i)).map_or(Ok(()), |h| reproducir(app, h.id))
}

#[tauri::command(async)]
fn huecos_rueda(app: State<Quipboard>) -> Vec<rueda::Hueco> {
    rueda::huecos(&tomar(&app.biblioteca))
}

// ---------- Guardar lo último que sonó ----------

fn poner_captura(app: &AppHandle, activa: bool) -> Res<()> {
    let q = app.state::<Quipboard>();
    {
        let mut captura = tomar(&q.captura);
        if !activa {
            *captura = None;
        } else if captura.is_none() {
            *captura = Some(Captura::new().map_err(|e| e.to_string())?);
        }
    }
    let _ = app.state::<PausarCaptura>().0.set_enabled(activa);
    if let Some(icono) = app.tray_by_id("bandeja") {
        let _ = icono.set_tooltip(Some(if activa {
            "Quipboard: recordando lo que suena"
        } else {
            "Quipboard"
        }));
    }
    let r = {
        let mut b = tomar(&q.biblioteca);
        b.ajustes.captura = activa;
        b.guardar_ajustes()
    };
    let _ = app.emit("cambio", ());
    r
}

#[tauri::command(async)]
fn activar_captura(app: AppHandle, activa: bool) -> Res<()> {
    poner_captura(&app, activa)
}

#[tauri::command(async)]
fn guardar_ultimo(app: AppHandle) -> Res<()> {
    guardar_lo_ultimo(&app)
}

fn guardar_lo_ultimo(app: &AppHandle) -> Res<()> {
    let q = app.state::<Quipboard>();
    let audio = tomar(&q.captura)
        .as_ref()
        .ok_or("Para guardar lo último que sonó, actívalo primero en Ajustes.")?
        .ultimos()
        .map_err(|e| e.to_string())?;
    // SAFETY: no recibe punteros.
    let t = unsafe { GetLocalTime() };
    let nombre = format!("Captura {:02}:{:02}", t.wHour, t.wMinute);
    let id = tomar(&q.biblioteca).agregar(Preparado::new(&nombre, audio), None)?;
    let _ = app.emit("guardado", id);
    Ok(())
}

// ---------- Guía de primer arranque ----------

#[derive(Serialize)]
struct Cable {
    instalado: bool,
    es_altavoz: bool,
}

#[tauri::command(async)]
fn estado_cable() -> Cable {
    let _ = iniciar_com();
    Cable { instalado: dispositivos::hay_cable(), es_altavoz: dispositivos::el_altavoz_es_el_cable() }
}

/// Se guarda en cada paso: instalar el cable obliga a reiniciar el PC.
#[tauri::command(async)]
fn guardar_paso(app: State<Quipboard>, paso: u8) -> Res<()> {
    let mut b = tomar(&app.biblioteca);
    b.ajustes.guia = paso;
    b.guardar_ajustes()
}

#[tauri::command(async)]
fn probar_auriculares(app: State<Quipboard>) {
    tomar(&app.motor).sonar_para_mi(&Arc::new(campana()));
}

#[derive(Serialize)]
struct Prueba {
    voz: bool,
    sonido: bool,
}

/// Graba unos segundos de CABLE Output mientras el usuario habla y suena una campana.
#[tauri::command(async)]
fn prueba_completa(app: State<Quipboard>) -> Res<Prueba> {
    let grabando = std::thread::spawn(|| {
        let _ = iniciar_com();
        prueba::grabar().map_err(|e| e.to_string())
    });
    std::thread::sleep(prueba::HABLAR);
    tomar(&app.motor).sonar(&Arc::new(campana()), AlRepetir::Reiniciar);
    let audio = grabando.join().map_err(|_| "La grabación de prueba falló.")??;
    let volumen = tomar(&app.biblioteca).ajustes.volumen_demas.powi(2);
    let r = prueba::analizar(&audio, volumen);
    let muestras = audio.iter().map(|m| (m.clamp(-1.0, 1.0) * 32_767.0) as i16).collect();
    *tomar(&app.grabacion) = Some(Arc::new(Audio { id: 0, muestras, ganancia: 1.0 }));
    Ok(Prueba { voz: r.voz, sonido: r.sonido })
}

#[tauri::command(async)]
fn oir_prueba(app: State<Quipboard>) {
    if let Some(audio) = &*tomar(&app.grabacion) {
        tomar(&app.motor).sonar_para_mi(audio);
    }
}

/// Lista cerrada: la ventana no puede abrir cualquier cosa.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Enlace {
    VbCable,
    SonidoWindows,
    PermisoMicrofono,
    Licencias,
}

#[tauri::command(async)]
fn abrir_enlace(app: AppHandle, enlace: Enlace) -> Res<()> {
    let destino = match enlace {
        Enlace::VbCable => "https://vb-audio.com/Cable/".into(),
        Enlace::SonidoWindows => "ms-settings:sound".into(),
        Enlace::PermisoMicrofono => "ms-settings:privacy-microphone".into(),
        Enlace::Licencias => app
            .path()
            .resolve("licencias.txt", tauri::path::BaseDirectory::Resource)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            // Windows no abre rutas con este prefijo.
            .trim_start_matches(r"\\?\")
            .to_string(),
    };
    let destino: String = destino;
    let _ = iniciar_com();
    let ruta = windows::core::HSTRING::from(destino);
    // SAFETY: `ruta` vive durante la llamada. Un resultado de 32 o menos es un error.
    let r = unsafe {
        ShellExecuteW(None, windows::core::w!("open"), &ruta, None, None, SW_SHOWNORMAL)
    };
    if r.0 as usize > 32 { Ok(()) } else { Err(format!("Windows no pudo abrir {ruta}")) }
}

// ---------- Arranque ----------

fn mostrar(app: &AppHandle) {
    if let Some(v) = app.get_webview_window("main") {
        let _ = v.show();
        let _ = v.unminimize();
        let _ = v.set_focus();
    }
}

fn bandeja(app: &tauri::App) -> tauri::Result<()> {
    let abrir = MenuItem::with_id(app, "abrir", "Abrir Quipboard", true, None::<&str>)?;
    let cortar_ = MenuItem::with_id(app, "cortar", "Cortar todo", true, None::<&str>)?;
    let pausar = MenuItem::with_id(app, "pausar", "Dejar de recordar lo que suena", false, None::<&str>)?;
    let salir = MenuItem::with_id(app, "salir", "Salir (dejarán de oírte)", true, None::<&str>)?;
    let mut icono = TrayIconBuilder::with_id("bandeja")
        .tooltip("Quipboard")
        .menu(&Menu::with_items(app, &[&abrir, &cortar_, &pausar, &salir])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "abrir" => mostrar(app),
            "cortar" => cortar(app),
            "pausar" => {
                // Cerrar el flujo puede tardar: fuera del hilo de la ventana.
                let app = app.clone();
                std::thread::spawn(move || poner_captura(&app, false));
            }
            "salir" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|icono, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                mostrar(icono.app_handle());
            }
        });
    if let Some(i) = app.default_window_icon() {
        icono = icono.icon(i.clone());
    }
    icono.build(app)?;
    app.manage(PausarCaptura(pausar));
    Ok(())
}

/// Avisa a la ventana solo cuando algo cambia.
fn vigilar_estado(app: AppHandle) {
    std::thread::spawn(move || {
        registrar_atajos(&app);
        if tomar(&app.state::<Quipboard>().biblioteca).ajustes.captura
            && let Err(e) = poner_captura(&app, true)
        {
            let _ = app.emit("aviso", e);
        }
        let mut anterior = None;
        let mut visible = true;
        loop {
            let ahora = app.get_webview_window("main").is_some_and(|v| {
                v.is_visible().unwrap_or(true) && !v.is_minimized().unwrap_or(false)
            });
            if ahora != visible {
                visible = ahora;
                let _ = app.emit("visible", visible);
            }
            let actual = estado_de(&tomar(&app.state::<Quipboard>().motor));
            if anterior.as_ref() != Some(&actual) {
                let _ = app.emit("estado", actual.clone());
                anterior = Some(actual);
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

fn main() {
    tauri::Builder::default()
        // Debe ir primero: abrirla otra vez muestra la que ya existe.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| mostrar(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, tecla, e| {
                    // Se anota aquí, en orden: un toque corto se suelta antes de que arranque su hilo.
                    let q = app.state::<Quipboard>();
                    if e.state() == ShortcutState::Released {
                        let desde = tomar(&q.pulsadas).remove(&tecla.id());
                        if desde.is_some_and(|d| d.elapsed() < IMPOSIBLE) {
                            let (app, tecla) = (app.clone(), *tecla);
                            std::thread::spawn(move || explicar_bloqueo(&app, tecla));
                        }
                    } else {
                        tomar(&q.pulsadas).insert(tecla.id(), Instant::now());
                        // Leer el sonido del disco no debe frenar la ventana.
                        let (app, tecla) = (app.clone(), *tecla);
                        std::thread::spawn(move || al_pulsar(&app, tecla));
                    }
                })
                .build(),
        )
        .setup(|app| {
            let biblioteca = Biblioteca::abrir(app.path().app_local_data_dir()?)?;
            let a = &biblioteca.ajustes;
            let motor = Motor::new(
                Some(Monitor::new(a.auriculares.clone())),
                Box::new(SalidaCable::new(a.microfono.clone())),
            )
            .map_err(|e| e.to_string())?;
            aplicar_volumenes(&motor, a);
            app.manage(Quipboard {
                motor: Mutex::new(motor),
                biblioteca: Mutex::new(biblioteca),
                cache: Mutex::default(),
                captura: Mutex::default(),
                ocupados: Mutex::default(),
                registro: Mutex::default(),
                pulsadas: Mutex::default(),
                grabacion: Mutex::default(),
            });
            // Se crea aquí y no en la configuración para poder pegar la lista de Discord sin otro permiso.
            tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                .enable_clipboard_access()
                .build()?;
            bandeja(app)?;
            vigilar_estado(app.handle().clone());
            Ok(())
        })
        .on_window_event(|ventana, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let app = ventana.state::<Quipboard>();
                if tomar(&app.biblioteca).ajustes.bandeja_explicada {
                    let _ = ventana.hide();
                } else {
                    let _ = ventana.emit("explicar_bandeja", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            abrir_biblioteca,
            estado,
            nivel_microfono,
            sonar,
            oir_para_mi,
            onda_de,
            oir_recorte,
            dejar_de_oir,
            oir_de_discord,
            agregar_de_discord,
            cortar_todo,
            importar,
            editar_sonido,
            eliminar_sonido,
            crear_categoria,
            renombrar_categoria,
            eliminar_categoria,
            volumenes,
            listar_dispositivos,
            elegir_dispositivos,
            grabar_atajo,
            probar_atajo,
            atajos_generales,
            huecos_rueda,
            activar_captura,
            guardar_ultimo,
            estado_cable,
            guardar_paso,
            probar_auriculares,
            prueba_completa,
            oir_prueba,
            abrir_enlace,
            ocultar
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Quipboard");
}
