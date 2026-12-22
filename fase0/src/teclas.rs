//! Atajos globales con RegisterHotKey, como los usará la app.

use std::thread::sleep;
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
    RegisterHotKey, VK_F8, VK_F13, VK_NUMPAD0, VK_NUMPAD1,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY};

pub struct Tecla {
    pub nombre: &'static str,
    vk: u16,
    mods: HOT_KEY_MODIFIERS,
}

const SIN: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(0);

pub const SONAR: Tecla = Tecla { nombre: "Num1", vk: VK_NUMPAD1.0, mods: SIN };
pub const CORTAR: Tecla = Tecla { nombre: "Num0", vk: VK_NUMPAD0.0, mods: SIN };
pub const CTRL_ALT_1: Tecla =
    Tecla { nombre: "Ctrl+Alt+1", vk: b'1' as u16, mods: HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0) };
pub const F8: Tecla = Tecla { nombre: "F8", vk: VK_F8.0, mods: SIN };
pub const SHIFT_F8: Tecla = Tecla { nombre: "Shift+F8", vk: VK_F8.0, mods: MOD_SHIFT };
pub const F13: Tecla = Tecla { nombre: "F13", vk: VK_F13.0, mods: SIN };

impl Tecla {
    /// Espera a que se suelte y devuelve los milisegundos que estuvo pulsada.
    pub fn esperar_soltar(&self) -> u32 {
        let mut ms = 0;
        while unsafe { GetAsyncKeyState(self.vk as i32) } < 0 {
            sleep(Duration::from_millis(10));
            ms += 10;
        }
        ms
    }
}

/// Registra las teclas y llama a `al_pulsar` con cada una. No vuelve.
pub fn escuchar(teclas: &[Tecla], mut al_pulsar: impl FnMut(&Tecla)) {
    for (i, t) in teclas.iter().enumerate() {
        match unsafe { RegisterHotKey(None, i as i32, t.mods | MOD_NOREPEAT, t.vk as u32) } {
            Ok(()) => println!("  atajo listo: {}", t.nombre),
            Err(e) => println!("  atajo NO disponible: {} ({e})", t.nombre),
        }
    }
    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        if msg.message == WM_HOTKEY {
            al_pulsar(&teclas[msg.wParam.0]);
        }
    }
}
