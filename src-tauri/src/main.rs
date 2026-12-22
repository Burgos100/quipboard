#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod biblioteca;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use biblioteca::{Ajustes, Biblioteca, Cambios, Categoria, Repetir, Res, Sonido, leer_wav, preparar};
use motor::importar::db_a_lineal;
use motor::mezclador::Sonido as Audio;
use motor::salida::{EstadoSalida, Monitor, SalidaCable};
use motor::{AlRepetir, Motor, dispositivos, iniciar_com};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use uuid::Uuid;

/// Memoria máxima para sonidos ya leídos.
const CACHE: usize = 64 * 1024 * 1024;

struct Metebulla {
    motor: Mutex<Motor>,
    biblioteca: Mutex<Biblioteca>,
    /// Del menos al más reciente.
    cache: Mutex<Vec<Arc<Audio>>>,
}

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

fn vista(b: &Biblioteca) -> Vista {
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
fn abrir_biblioteca(app: State<Metebulla>) -> Vista {
    vista(&tomar(&app.biblioteca))
}

#[tauri::command(async)]
fn estado(app: State<Metebulla>) -> Estado {
    estado_de(&tomar(&app.motor))
}

#[tauri::command(async)]
fn sonar(ventana: AppHandle, app: State<Metebulla>, id: Uuid) -> Res<()> {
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
    let ms = if motor.progreso(id.as_u128()).is_some() { datos.duracion_ms } else { 0 };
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
        muestras: leer_wav(ruta)?,
        ganancia: db_a_lineal(normalizacion + s.volumen_db),
    });
    cache.push(audio.clone());
    let mut total: usize = cache.iter().map(|a| a.muestras.len() * 2).sum();
    while total > CACHE && cache.len() > 1 {
        total -= cache.remove(0).muestras.len() * 2;
    }
    Ok(audio)
}

fn cortar(app: &AppHandle) {
    tomar(&app.state::<Metebulla>().motor).cortar_todo();
    let _ = app.emit("corte", ());
}

#[tauri::command(async)]
fn cortar_todo(ventana: AppHandle) {
    cortar(&ventana);
}

/// Los que fallan se informan sin frenar a los demás.
#[tauri::command(async)]
fn importar(app: State<Metebulla>, rutas: Vec<PathBuf>, categoria: Option<Uuid>) -> Vec<Fallo> {
    let mut fallos = Vec::new();
    for ruta in rutas {
        let r = if ruta.is_dir() {
            Err("Es una carpeta. Suelta los archivos que tiene dentro.".into())
        } else {
            preparar(&ruta).and_then(|p| tomar(&app.biblioteca).agregar(p, categoria))
        };
        if let Err(motivo) = r {
            let archivo = ruta.file_name().unwrap_or_default().to_string_lossy().into_owned();
            fallos.push(Fallo { archivo, motivo });
        }
    }
    fallos
}

#[tauri::command(async)]
fn editar_sonido(app: State<Metebulla>, id: Uuid, cambios: Cambios) -> Res<()> {
    tomar(&app.biblioteca).editar(id, cambios)?;
    // La ganancia va dentro del sonido cargado.
    tomar(&app.cache).retain(|a| a.id != id.as_u128());
    Ok(())
}

#[tauri::command(async)]
fn eliminar_sonido(app: State<Metebulla>, id: Uuid) -> Res<()> {
    let archivo = tomar(&app.biblioteca).quitar(id)?;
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
fn crear_categoria(app: State<Metebulla>, nombre: String) -> Res<Uuid> {
    tomar(&app.biblioteca).crear_categoria(&nombre)
}

#[tauri::command(async)]
fn renombrar_categoria(app: State<Metebulla>, id: Uuid, nombre: String) -> Res<()> {
    tomar(&app.biblioteca).renombrar_categoria(id, &nombre)
}

#[tauri::command(async)]
fn eliminar_categoria(app: State<Metebulla>, id: Uuid) -> Res<()> {
    tomar(&app.biblioteca).quitar_categoria(id)
}

/// `guardar` es falso mientras se arrastra el deslizador.
#[tauri::command(async)]
fn volumenes(app: State<Metebulla>, mi: f32, demas: f32, guardar: bool) -> Res<()> {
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
    app: State<Metebulla>,
    microfono: Option<String>,
    auriculares: Option<String>,
) -> Res<()> {
    let mut b = tomar(&app.biblioteca);
    let mut m = tomar(&app.motor);
    m.elegir_microfono(microfono.clone());
    m.elegir_auriculares(auriculares.clone());
    b.ajustes.microfono = microfono;
    b.ajustes.auriculares = auriculares;
    b.guardar_ajustes()
}

/// El usuario ya leyó que la app sigue abierta en la bandeja.
#[tauri::command(async)]
fn ocultar(ventana: tauri::WebviewWindow, app: State<Metebulla>) -> Res<()> {
    let _ = ventana.hide();
    let mut b = tomar(&app.biblioteca);
    b.ajustes.bandeja_explicada = true;
    b.guardar_ajustes()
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
    let abrir = MenuItem::with_id(app, "abrir", "Abrir Metebulla", true, None::<&str>)?;
    let cortar_ = MenuItem::with_id(app, "cortar", "Cortar todo", true, None::<&str>)?;
    let salir = MenuItem::with_id(app, "salir", "Salir (dejarán de oírte)", true, None::<&str>)?;
    let mut icono = TrayIconBuilder::with_id("bandeja")
        .tooltip("Metebulla")
        .menu(&Menu::with_items(app, &[&abrir, &cortar_, &salir])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "abrir" => mostrar(app),
            "cortar" => cortar(app),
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
    Ok(())
}

/// Avisa a la ventana solo cuando algo cambia.
fn vigilar_estado(app: AppHandle) {
    std::thread::spawn(move || {
        let mut anterior = None;
        loop {
            let actual = estado_de(&tomar(&app.state::<Metebulla>().motor));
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
        .setup(|app| {
            let biblioteca = Biblioteca::abrir(app.path().app_local_data_dir()?)?;
            let a = &biblioteca.ajustes;
            let motor = Motor::new(
                Some(Monitor::new(a.auriculares.clone())),
                Box::new(SalidaCable::new(a.microfono.clone())),
            )
            .map_err(|e| e.to_string())?;
            aplicar_volumenes(&motor, a);
            app.manage(Metebulla {
                motor: Mutex::new(motor),
                biblioteca: Mutex::new(biblioteca),
                cache: Mutex::default(),
            });
            bandeja(app)?;
            vigilar_estado(app.handle().clone());
            Ok(())
        })
        .on_window_event(|ventana, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let app = ventana.state::<Metebulla>();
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
            sonar,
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
            ocultar
        ])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Metebulla");
}
