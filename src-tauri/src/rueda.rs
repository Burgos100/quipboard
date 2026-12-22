//! La rueda de sonidos: mantener su tecla, mover el ratón hacia un favorito y soltar.

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindowBuilder};
use uuid::Uuid;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::{
    GetRawInputData, HRAWINPUT, MOUSE_MOVE_ABSOLUTE, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RID_INPUT, RIDEV_INPUTSINK, RIDEV_REMOVE, RIM_TYPEMOUSE, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, HWND_MESSAGE, HWND_TOPMOST, MSG,
    MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, SW_HIDE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_INPUT,
};

use crate::biblioteca::{Biblioteca, Color, Res};

pub const HUECOS: usize = 8;
const VENTANA: &str = "rueda";
const LADO: f64 = 480.0;
/// Cuánto hay que mover el ratón para salir del centro, y hasta dónde se cuenta: así cambiar al
/// lado contrario no obliga a deshacer un movimiento largo.
const CENTRO: f64 = 45.0;
const BORDE: f64 = 140.0;

#[derive(Serialize)]
pub struct Hueco {
    pub id: Uuid,
    nombre: String,
    emoji: Option<String>,
    color: Color,
}

/// Los primeros favoritos, en el orden del panel.
pub fn huecos(b: &Biblioteca) -> Vec<Hueco> {
    let favoritos = b.sonidos().iter().filter(|s| s.favorito && b.ruta(s.id).exists());
    favoritos
        .take(HUECOS)
        .map(|s| Hueco { id: s.id, nombre: s.nombre.clone(), emoji: s.emoji.clone(), color: s.color })
        .collect()
}

/// Existe solo mientras tiene una tecla asignada: cada ventana gasta memoria.
pub fn preparar(app: &AppHandle, hace_falta: bool) -> tauri::Result<()> {
    match app.get_webview_window(VENTANA) {
        Some(v) if !hace_falta => v.destroy(),
        None if hace_falta => {
            let v = WebviewWindowBuilder::new(app, VENTANA, WebviewUrl::default())
                .title("Rueda de sonidos")
                .inner_size(LADO, LADO)
                .visible(false)
                .focusable(false)
                .focused(false)
                .decorations(false)
                .shadow(false)
                .resizable(false)
                .transparent(true)
                .always_on_top(true)
                .skip_taskbar(true)
                .build()?;
            v.set_ignore_cursor_events(true)
        }
        _ => Ok(()),
    }
}

/// Muestra la rueda mientras `sigue` y devuelve el hueco elegido al soltar.
pub fn elegir(app: &AppHandle, sigue: impl Fn() -> bool) -> Res<Option<usize>> {
    if !sigue() {
        return Ok(None);
    }
    let v = app.get_webview_window(VENTANA).ok_or("La rueda todavía se está abriendo. Prueba otra vez.")?;
    let hwnd = v.hwnd().map_err(|e| e.to_string())?.0;
    let avisar = |h: Option<usize>| {
        let _ = app.emit_to(VENTANA, "hueco", h);
    };
    avisar(None);
    colocar(app, &v).map_err(|e| e.to_string())?;
    // SAFETY: es la ventana de `v`. Mostrarla así no le quita el foco al juego.
    let _ = unsafe {
        SetWindowPos(HWND(hwnd), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW)
    };
    let r = seguir_raton(sigue, avisar).map_err(|e| format!("Windows no dejó leer el ratón: {e}"));
    // Se limpia antes de esconderla: si no, la próxima vez parpadea lo elegido ahora.
    avisar(None);
    let hwnd = hwnd as usize;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(40));
        // SAFETY: si la ventana ya no existe, la llamada falla sin más.
        let _ = unsafe { ShowWindow(HWND(hwnd as _), SW_HIDE) };
    });
    r
}

/// Centrada en el cursor, sin salirse del monitor.
fn colocar(app: &AppHandle, v: &tauri::WebviewWindow) -> tauri::Result<()> {
    let c = app.cursor_position()?;
    let Some(m) = app.monitor_from_point(c.x, c.y)? else { return Ok(()) };
    let lado = LADO * m.scale_factor();
    let dentro = |c: f64, inicio: i32, largo: u32| {
        let (inicio, largo) = (f64::from(inicio), f64::from(largo));
        (c - lado / 2.0).min(inicio + largo - lado).max(inicio) as i32
    };
    v.set_position(PhysicalPosition::new(
        dentro(c.x, m.position().x, m.size().width),
        dentro(c.y, m.position().y, m.size().height),
    ))?;
    v.set_size(PhysicalSize::new(lado as u32, lado as u32))
}

/// El primero está arriba y siguen como las agujas del reloj.
fn hueco_en(x: f64, y: f64) -> Option<usize> {
    if x.hypot(y) < CENTRO {
        return None;
    }
    let vuelta = x.atan2(-y) / std::f64::consts::TAU;
    Some((vuelta * HUECOS as f64).round().rem_euclid(HUECOS as f64) as usize)
}

/// Suma un movimiento sin pasar del borde.
fn mover((x, y): (f64, f64), dx: f64, dy: f64) -> (f64, f64) {
    let (x, y) = (x + dx, y + dy);
    let exceso = (x.hypot(y) / BORDE).max(1.0);
    (x / exceso, y / exceso)
}

/// Lee el movimiento y no la posición: muchos juegos esconden el cursor y lo dejan quieto.
fn seguir_raton(sigue: impl Fn() -> bool, avisar: impl Fn(Option<usize>)) -> windows::core::Result<Option<usize>> {
    let registrar = |flags, destino| {
        let raton = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 2, dwFlags: flags, hwndTarget: destino };
        // SAFETY: `raton` vive durante la llamada.
        unsafe { RegisterRawInputDevices(&[raton], size_of::<RAWINPUTDEVICE>() as u32) }
    };
    // SAFETY: ventana solo para mensajes, creada, leída y destruida en este hilo.
    let v = unsafe {
        CreateWindowExW(
            Default::default(), windows::core::w!("STATIC"), None, Default::default(),
            0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None,
        )?
    };
    let mut elegido = None;
    let r = registrar(RIDEV_INPUTSINK, v);
    if r.is_ok() {
        let mut punto = (0.0, 0.0);
        let mut absoluto = None;
        while sigue() {
            // SAFETY: `m` es válido y los mensajes son de este hilo.
            unsafe {
                MsgWaitForMultipleObjects(None, false, 15, QS_ALLINPUT);
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_INPUT
                        && let Some((dx, dy)) = leer(HRAWINPUT(m.lParam.0 as _), &mut absoluto)
                    {
                        punto = mover(punto, dx, dy);
                    }
                    DispatchMessageW(&m);
                }
            }
            let ahora = hueco_en(punto.0, punto.1);
            if ahora != elegido {
                elegido = ahora;
                avisar(ahora);
            }
        }
        let _ = registrar(RIDEV_REMOVE, HWND::default());
    }
    // SAFETY: la creó este hilo.
    let _ = unsafe { DestroyWindow(v) };
    r.map(|()| elegido)
}

fn leer(entrada: HRAWINPUT, absoluto: &mut Option<(i32, i32)>) -> Option<(f64, f64)> {
    let mut dato = RAWINPUT::default();
    let mut largo = size_of::<RAWINPUT>() as u32;
    // SAFETY: `dato` tiene `largo` bytes; la unión se lee según su tipo.
    let raton = unsafe {
        let n = GetRawInputData(
            entrada, RID_INPUT, Some((&raw mut dato).cast()), &mut largo, size_of::<RAWINPUTHEADER>() as u32,
        );
        if n == u32::MAX || dato.header.dwType != RIM_TYPEMOUSE.0 {
            return None;
        }
        dato.data.mouse
    };
    let (x, y) = (raton.lLastX, raton.lLastY);
    if raton.usFlags.0 & MOUSE_MOVE_ABSOLUTE.0 == 0 {
        return Some((x.into(), y.into()));
    }
    // Escritorio remoto y tabletas mandan la posición, de 0 a 65535 en toda la pantalla.
    let (ax, ay) = absoluto.replace((x, y))?;
    Some((f64::from(x - ax) * 1920.0 / 65_535.0, f64::from(y - ay) * 1080.0 / 65_535.0))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_direccion_tiene_su_hueco() {
        assert_eq!(hueco_en(0.0, 0.0), None);
        assert_eq!(hueco_en(20.0, 20.0), None);
        let d = 100.0;
        let vueltas = [(0.0, -d), (d, -d), (d, 0.0), (d, d), (0.0, d), (-d, d), (-d, 0.0), (-d, -d)];
        for (i, (x, y)) in vueltas.into_iter().enumerate() {
            assert_eq!(hueco_en(x, y), Some(i));
        }
        // A los dos lados de la vertical sigue siendo el de arriba.
        assert_eq!(hueco_en(-10.0, -d), Some(0));
    }

    #[test]
    fn un_movimiento_largo_se_deshace_pronto() {
        let p = mover((0.0, 0.0), 9_000.0, 0.0);
        assert_eq!(hueco_en(p.0, p.1), Some(2));
        let p = mover(p, -(BORDE + CENTRO + 1.0), 0.0);
        assert_eq!(hueco_en(p.0, p.1), Some(6));
    }
}
