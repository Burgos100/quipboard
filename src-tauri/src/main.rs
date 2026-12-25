#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod biblioteca;
mod celular;
mod rueda;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use biblioteca::{
    Ajustes, Atajo, Biblioteca, Cambios, Categoria, DeDiscord, Efectos, Preparado, Recorte, Repetir, Res, Sonido, decodificar, leer_sonido,
    onda, preparar, recorte_valido,
};
use celular::{Pedido, Respuesta, Servidor};
use motor::captura::Captura;
use motor::importar::{db_a_lineal, ganancia_de};
use motor::mezclador::Sonido as Audio;
use motor::prueba::{self, campana};
use motor::salida::{EstadoSalida, Monitor, SalidaCable};
use motor::{AlRepetir, HZ, Motor, dispositivos, iniciar_com};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent, Wry};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_updater::UpdaterExt;
use uuid::Uuid;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::Foundation::{CloseHandle, ERROR_CANCELLED};
use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW, ShellExecuteW};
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
    servidor: Mutex<Option<Servidor>>,
}

/// Opción de la bandeja que solo se puede usar con la captura activa.
struct PausarCaptura(MenuItem<Wry>);

/// Un pánico en otra orden no debe dejar la app muda para siempre.
fn tomar<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- Lo que ve la ventana ----------

#[derive(Clone, Serialize)]
struct SonidoVista {
    #[serde(flatten)]
    sonido: Sonido,
    perdido: bool,
    usos: u32,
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

/// Lo que cambia sin tocar los sonidos: así no viajan sus imágenes de nuevo.
#[derive(Clone, Serialize)]
struct Cambio {
    ajustes: Ajustes,
    ocupados: Vec<String>,
}

#[derive(Serialize)]
struct Agregado {
    sonido: SonidoVista,
    categoria: Option<Categoria>,
}

fn sonido_vista(b: &Biblioteca, s: &Sonido) -> SonidoVista {
    SonidoVista { sonido: s.clone(), perdido: !b.ruta(s.id).exists(), usos: b.usos(s.id) }
}

fn ver_sonido(app: &Quipboard, id: Uuid) -> Res<SonidoVista> {
    let b = tomar(&app.biblioteca);
    Ok(sonido_vista(&b, b.sonido(id)?))
}

fn avisar_cambio(app: &AppHandle) {
    let q = app.state::<Quipboard>();
    let ocupados = tomar(&q.ocupados).clone();
    let ajustes = tomar(&q.biblioteca).ajustes.clone();
    let _ = app.emit("cambio", Cambio { ajustes, ocupados });
}

fn vista(b: &Biblioteca, ocupados: Vec<String>) -> Vista {
    Vista {
        sonidos: b.sonidos().iter().map(|s| sonido_vista(b, s)).collect(),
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
    reproducir(&ventana, id).map(drop)
}

/// Devuelve cuánto durará, o cero si se detuvo.
fn reproducir(ventana: &AppHandle, id: Uuid) -> Res<u32> {
    let app = ventana.state::<Quipboard>();
    let (audio, datos) = audio_de(&app, id)?;
    let repetir = match datos.al_repetir {
        Repetir::Reiniciar => AlRepetir::Reiniciar,
        Repetir::Superponer => AlRepetir::Superponer,
        Repetir::Detener => AlRepetir::Detener,
    };
    let ms = {
        let mut motor = tomar(&app.motor);
        motor.sonar(&audio, repetir);
        if motor.progreso(id.as_u128()).is_some() { datos.suena_ms() } else { 0 }
    };
    if ms > 0 {
        tomar(&app.biblioteca).contar_uso(id);
    }
    let _ = ventana.emit("suena", Suena { id, ms });
    Ok(ms)
}

/// La caché se toma antes que los datos: si alguien edita el sonido a mitad de la lectura, lo quita
/// de la caché después y no queda la versión vieja.
fn audio_de(app: &Quipboard, id: Uuid) -> Res<(Arc<Audio>, Sonido)> {
    let mut cache = tomar(&app.cache);
    let (datos, ruta) = {
        let b = tomar(&app.biblioteca);
        (b.sonido(id)?.clone(), b.ruta(id))
    };
    Ok((cargar(&mut cache, &datos, &ruta)?, datos))
}

/// Qué sonidos caben en la caché, con los que tienen atajo o son favoritos primero.
fn para_precargar(sonidos: &[Sonido]) -> Vec<Uuid> {
    let mut orden: Vec<&Sonido> = sonidos.iter().collect();
    orden.sort_by_key(|s| s.atajo.is_none() && !s.favorito);
    let mut libre = CACHE;
    orden.retain(|s| {
        let bytes = s.suena_ms() as usize * HZ / 1_000 * 4;
        let cabe = bytes <= libre;
        libre -= if cabe { bytes } else { 0 };
        cabe
    });
    orden.into_iter().map(|s| s.id).collect()
}

/// El primer toque no espera al disco.
fn precargar(app: &Quipboard) {
    let ids = para_precargar(tomar(&app.biblioteca).sonidos());
    for id in ids {
        let _ = audio_de(app, id);
    }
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
        muestras: leer_sonido(ruta, s.recorte, s.efectos)?,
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
    let (audio, _) = audio_de(&app, id)?;
    oir(&app, audio.muestras.clone(), audio.ganancia);
    Ok(())
}

#[tauri::command(async)]
fn onda_de(app: State<Quipboard>, id: Uuid, columnas: usize) -> Res<Vec<u8>> {
    let ruta = tomar(&app.biblioteca).ruta(id);
    onda(&ruta, columnas.clamp(1, 2_000))
}

/// Un recorte o unos efectos que todavía no se guardan, tal como quedarían.
#[tauri::command(async)]
fn oir_cambio(app: State<Quipboard>, id: Uuid, recorte: Option<Recorte>, efectos: Efectos) -> Res<()> {
    let (s, ruta) = {
        let b = tomar(&app.biblioteca);
        (b.sonido(id)?.clone(), b.ruta(id))
    };
    let muestras = leer_sonido(&ruta, recorte_valido(recorte, s.duracion_ms), efectos.valido())?;
    let pareja = if s.normalizar { ganancia_de(&muestras).map_err(|e| e.to_string())? } else { 0.0 };
    oir(&app, muestras, db_a_lineal(pareja + s.volumen_db));
    Ok(())
}

#[tauri::command(async)]
fn dejar_de_oir(app: State<Quipboard>) {
    tomar(&app.motor).detener(0);
}

fn cuerpo<'a>(pedido: &'a Request) -> Res<&'a [u8]> {
    match pedido.body() {
        InvokeBody::Raw(datos) => Ok(datos),
        InvokeBody::Json(_) => Err("El audio llegó en un formato inesperado.".into()),
    }
}

/// Separa un JSON y el audio que viene detrás: `[largo del JSON en 4 bytes][JSON][audio]`.
fn separar(datos: &[u8]) -> Option<(&[u8], &[u8])> {
    let (largo, resto) = datos.split_first_chunk::<4>()?;
    resto.split_at_checked(u32::from_le_bytes(*largo) as usize)
}

// La ventana descarga el audio: solo tiene permiso para conectarse al servidor de audios de Discord.
#[tauri::command(async)]
fn oir_de_discord(app: State<Quipboard>, pedido: Request) -> Res<()> {
    let audio = decodificar(cuerpo(&pedido)?.to_vec())?;
    oir(&app, audio.muestras, db_a_lineal(audio.ganancia_db));
    Ok(())
}

#[tauri::command(async)]
fn agregar_de_discord(app: State<Quipboard>, pedido: Request) -> Res<Agregado> {
    let (datos, audio) = separar(cuerpo(&pedido)?).ok_or("El audio llegó incompleto.")?;
    let sonido: DeDiscord = serde_json::from_slice(datos).map_err(|e| e.to_string())?;
    let nuevo = Preparado::new(&sonido.nombre, decodificar(audio.to_vec())?);
    let agregado = {
        let mut b = tomar(&app.biblioteca);
        let id = b.agregar_de_discord(nuevo, sonido)?;
        let s = b.sonido(id)?;
        let categoria = b.categorias().iter().find(|c| Some(c.id) == s.categoria).cloned();
        Agregado { sonido: sonido_vista(&b, s), categoria }
    };
    let _ = audio_de(&app, agregado.sonido.sonido.id);
    Ok(agregado)
}

fn cortar(app: &AppHandle) {
    tomar(&app.state::<Quipboard>().motor).cortar_todo();
    let _ = app.emit("corte", ());
}

#[tauri::command(async)]
fn cortar_todo(ventana: AppHandle) {
    cortar(&ventana);
}

#[tauri::command(async)]
fn importar(app: State<Quipboard>, ruta: PathBuf, categoria: Option<Uuid>) -> Res<SonidoVista> {
    let hacer = || {
        if ruta.is_dir() {
            return Err("Es una carpeta. Suelta los archivos que tiene dentro.".into());
        }
        let nuevo = preparar(&ruta)?;
        let id = tomar(&app.biblioteca).agregar(nuevo, categoria)?;
        let _ = audio_de(&app, id);
        ver_sonido(&app, id)
    };
    hacer().map_err(|motivo: String| {
        format!("{}: {motivo}", ruta.file_name().unwrap_or_default().to_string_lossy())
    })
}

#[tauri::command(async)]
fn editar_sonido(ventana: AppHandle, app: State<Quipboard>, id: Uuid, cambios: Cambios) -> Res<SonidoVista> {
    tomar(&app.biblioteca).editar(id, cambios)?;
    // La ganancia va dentro del sonido cargado.
    tomar(&app.cache).retain(|a| a.id != id.as_u128());
    let _ = audio_de(&app, id);
    registrar_atajos(&ventana);
    ver_sonido(&app, id)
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
fn crear_categoria(app: State<Quipboard>, nombre: String) -> Res<Categoria> {
    tomar(&app.biblioteca).crear_categoria(&nombre)
}

#[tauri::command(async)]
fn renombrar_categoria(app: State<Quipboard>, id: Uuid, nombre: String) -> Res<Categoria> {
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
    let r = {
        let mut b = tomar(&app.biblioteca);
        let mut m = tomar(&app.motor);
        m.elegir_microfono(microfono.clone());
        m.elegir_auriculares(auriculares.clone());
        b.ajustes.microfono = microfono;
        b.ajustes.auriculares = auriculares;
        b.guardar_ajustes()
    };
    avisar_cambio(&ventana);
    r
}

#[tauri::command(async)]
fn limpiar_voz(ventana: AppHandle, app: State<Quipboard>, activo: bool) -> Res<()> {
    let r = {
        let mut b = tomar(&app.biblioteca);
        tomar(&app.motor).limpiar_voz(activo);
        b.ajustes.limpiar_voz = activo;
        b.guardar_ajustes()
    };
    avisar_cambio(&ventana);
    r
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
    avisar_cambio(app);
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
        id => id.parse().map_err(|_| String::new()).and_then(|id| reproducir(app, id)).map(drop),
    };
    if let Err(e) = r {
        let _ = app.emit("aviso", e);
    }
}

fn usar_rueda(app: &AppHandle, tecla: u32) -> Res<()> {
    let q = app.state::<Quipboard>();
    let huecos = rueda::huecos(&tomar(&q.biblioteca));
    let elegido = rueda::elegir(app, || tomar(&q.pulsadas).contains_key(&tecla))?;
    elegido.and_then(|i| huecos.get(i)).map_or(Ok(()), |h| reproducir(app, h.id).map(drop))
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
    avisar_cambio(app);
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
    let _ = audio_de(&q, id);
    let _ = app.emit("guardado", ver_sonido(&q, id)?);
    Ok(())
}

// ---------- Mando desde el celular ----------

#[derive(Serialize)]
struct ParaCelular {
    sonidos: Vec<SonidoVista>,
    categorias: Vec<Categoria>,
}

/// La página es pública y no dice nada del usuario; todo lo demás pide la clave.
fn atender(app: &AppHandle, p: &Pedido) -> Respuesta {
    let q = app.state::<Quipboard>();
    let archivo = match p.ruta.as_str() {
        "/" => Some("celular.html"),
        r if r.starts_with("/assets/") => Some(r),
        _ => None,
    };
    if let ("GET", Some(archivo)) = (p.metodo.as_str(), archivo) {
        return match app.asset_resolver().get(archivo.into()) {
            Some(a) => Respuesta { codigo: 200, tipo: a.mime_type, cuerpo: a.bytes },
            None => Respuesta::texto(404, "No existe."),
        };
    }
    if p.clave.is_none() || p.clave != tomar(&q.biblioteca).ajustes.celular {
        return Respuesta::texto(401, "Este celular no está vinculado.");
    }
    match (p.metodo.as_str(), p.ruta.as_str()) {
        ("GET", "/api/sonidos") => {
            let Vista { sonidos, categorias, .. } = vista(&tomar(&q.biblioteca), vec![]);
            match serde_json::to_vec(&ParaCelular { sonidos, categorias }) {
                Ok(cuerpo) => Respuesta { codigo: 200, tipo: "application/json".into(), cuerpo },
                Err(e) => Respuesta::texto(500, e.to_string()),
            }
        }
        ("POST", "/api/cortar") => {
            cortar(app);
            Respuesta::texto(200, "")
        }
        ("POST", ruta) => match ruta.strip_prefix("/api/sonar/").and_then(|id| id.parse().ok()) {
            Some(id) => match reproducir(app, id) {
                Ok(ms) => Respuesta::texto(200, ms.to_string()),
                Err(e) => Respuesta::texto(409, e),
            },
            None => Respuesta::texto(404, "No existe."),
        },
        _ => Respuesta::texto(404, "No existe."),
    }
}

fn encender_celular(app: &AppHandle) -> Res<()> {
    let q = app.state::<Quipboard>();
    let mut servidor = tomar(&q.servidor);
    if servidor.is_none() {
        let app = app.clone();
        let nuevo = Servidor::new(celular::PUERTO, move |p| atender(&app, p));
        *servidor = Some(nuevo.map_err(|e| format!("No se pudo encender el mando del celular: {e}"))?);
    }
    Ok(())
}

/// Encenderlo crea una clave nueva y apagarlo la borra: así se desvinculan todos los celulares.
#[tauri::command(async)]
fn usar_celular(app: AppHandle, activo: bool) -> Res<()> {
    let q = app.state::<Quipboard>();
    if activo {
        encender_celular(&app)?;
    } else {
        let apagado = tomar(&q.servidor).take();
        drop(apagado);
    }
    let r = {
        let mut b = tomar(&q.biblioteca);
        b.ajustes.celular = activo.then(Uuid::new_v4);
        b.guardar_ajustes()
    };
    avisar_cambio(&app);
    r
}

#[tauri::command(async)]
fn direccion_celular() -> Option<String> {
    celular::direccion()
}

// ---------- Guía de primer arranque ----------

#[derive(Serialize)]
struct Cable {
    instalado: bool,
    es_altavoz: bool,
    /// Esta copia de Quipboard trae el instalador de VB-CABLE.
    incluido: bool,
}

/// El instalador original de VB-Audio, que viaja sin cambios junto a la app.
fn instalador_cable(app: &AppHandle) -> Option<PathBuf> {
    let ruta = app.path().resolve("vbcable/VBCABLE_Setup_x64.exe", tauri::path::BaseDirectory::Resource);
    ruta.ok().filter(|r| r.exists())
}

#[tauri::command(async)]
fn estado_cable(app: AppHandle) -> Cable {
    let _ = iniciar_com();
    Cable {
        instalado: dispositivos::hay_cable(),
        es_altavoz: dispositivos::el_altavoz_es_el_cable(),
        incluido: instalador_cable(&app).is_some(),
    }
}

/// Windows pide permiso de administrador. Termina cuando el instalador se cierra.
#[tauri::command(async)]
fn instalar_cable(app: AppHandle) -> Res<()> {
    let ruta = instalador_cable(&app).ok_or("Esta copia no trae VB-CABLE. Descárgalo de su web.")?;
    let ruta = sin_prefijo(&ruta);
    let carpeta = ruta.trim_end_matches("VBCABLE_Setup_x64.exe").into();
    let (ruta, carpeta): (windows::core::HSTRING, windows::core::HSTRING) = (ruta.into(), carpeta);
    let _ = iniciar_com();
    let mut pedido = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: windows::core::w!("runas"),
        lpFile: windows::core::PCWSTR(ruta.as_ptr()),
        lpParameters: windows::core::w!("-i -h"),
        lpDirectory: windows::core::PCWSTR(carpeta.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: los textos viven durante la llamada y el proceso se cierra una sola vez.
    unsafe {
        ShellExecuteExW(&mut pedido).map_err(|e| {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                "Windows no recibió tu permiso, así que no se instaló nada.".to_string()
            } else {
                format!("No se pudo abrir el instalador de VB-CABLE: {e}")
            }
        })?;
        WaitForSingleObject(pedido.hProcess, INFINITE);
        let _ = CloseHandle(pedido.hProcess);
    }
    Ok(())
}

/// Windows no abre rutas con el prefijo `\\?\`.
fn sin_prefijo(ruta: &Path) -> String {
    ruta.to_string_lossy().trim_start_matches(r"\\?\").to_string()
}

// ---------- Actualizaciones ----------
// Solo cuando el usuario lo pide: Quipboard no se conecta por su cuenta.

#[tauri::command]
async fn buscar_version(app: AppHandle) -> Res<Option<String>> {
    let nueva = app.updater().map_err(|e| e.to_string())?.check().await;
    let nueva = nueva.map_err(|e| format!("No se pudo buscar una versión nueva. Revisa tu internet. ({e})"))?;
    Ok(nueva.map(|n| n.version))
}

/// Descarga, comprueba la firma e instala. Si todo va bien no vuelve: Quipboard se cierra y se abre.
#[tauri::command]
async fn actualizar(app: AppHandle) -> Res<()> {
    let nueva = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let nueva = nueva.ok_or("Ya tienes la última versión.")?;
    let r = nueva.download_and_install(|_, _| {}, || {}).await;
    r.map_err(|e| format!("No se pudo actualizar. Tu versión sigue igual. ({e})"))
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
            .map(|r| sin_prefijo(&r))
            .map_err(|e| e.to_string())?,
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
            "salir" => {
                tomar(&app.state::<Quipboard>().biblioteca).guardar_usos();
                app.exit(0);
            }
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
    let otra = app.clone();
    std::thread::spawn(move || precargar(&otra.state::<Quipboard>()));
    std::thread::spawn(move || {
        registrar_atajos(&app);
        if tomar(&app.state::<Quipboard>().biblioteca).ajustes.captura
            && let Err(e) = poner_captura(&app, true)
        {
            let _ = app.emit("aviso", e);
        }
        if tomar(&app.state::<Quipboard>().biblioteca).ajustes.celular.is_some()
            && let Err(e) = encender_celular(&app)
        {
            let _ = app.emit("aviso", e);
        }
        let mut usos_guardados = Instant::now();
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
            if usos_guardados.elapsed() > Duration::from_secs(30) {
                tomar(&app.state::<Quipboard>().biblioteca).guardar_usos();
                usos_guardados = Instant::now();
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
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            motor.limpiar_voz(a.limpiar_voz);
            app.manage(Quipboard {
                motor: Mutex::new(motor),
                biblioteca: Mutex::new(biblioteca),
                cache: Mutex::default(),
                captura: Mutex::default(),
                ocupados: Mutex::default(),
                registro: Mutex::default(),
                pulsadas: Mutex::default(),
                grabacion: Mutex::default(),
                servidor: Mutex::default(),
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
            oir_cambio,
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
            limpiar_voz,
            grabar_atajo,
            probar_atajo,
            atajos_generales,
            huecos_rueda,
            activar_captura,
            guardar_ultimo,
            usar_celular,
            direccion_celular,
            estado_cable,
            instalar_cable,
            buscar_version,
            actualizar,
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_audio_de_discord_se_separa_de_sus_datos() {
        assert_eq!(separar(b"\x02\0\0\0{}audio"), Some((&b"{}"[..], &b"audio"[..])));
        for roto in [&b""[..], b"\x02\0", b"\xff\xff\xff\xff{}"] {
            assert_eq!(separar(roto), None);
        }
    }

    #[test]
    fn se_precarga_lo_que_cabe_y_lo_favorito_primero() {
        let sonido = |ms: u32, favorito: bool| -> Sonido {
            serde_json::from_value(serde_json::json!({
                "id": Uuid::new_v4(), "nombre": "x", "color": "hielo", "categoria": null,
                "duracion_ms": ms, "volumen_db": 0, "ganancia_normalizacion_db": 0,
                "normalizar": true, "al_repetir": "detener", "favorito": favorito,
            }))
            .unwrap()
        };
        // Caben unos 349 s: el segundo de 200 s sobra, pero el corto de después no.
        let s = [sonido(200_000, false), sonido(200_000, true), sonido(1_000, false)];
        assert_eq!(para_precargar(&s), [s[1].id, s[2].id]);
    }
}
