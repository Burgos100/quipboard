//! El camino de tiempo real no reserva ni libera memoria: hacerlo puede bloquear y causar cortes.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use motor::limitador::Limitador;
use motor::mezclador::{Sonido, mezclador};
use motor::microfono::{Salud, microfono};
use motor::{BLOQUE, HZ};

struct Contador;

thread_local! {
    static VIGILAR: Cell<bool> = const { Cell::new(false) };
    static CUENTA: Cell<usize> = const { Cell::new(0) };
}

fn anotar() {
    if VIGILAR.get() {
        CUENTA.set(CUENTA.get() + 1);
    }
}

// SAFETY: delega todo en el asignador del sistema.
unsafe impl GlobalAlloc for Contador {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        anotar();
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        anotar();
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static ASIGNADOR: Contador = Contador;

#[test]
fn el_camino_de_audio_no_toca_la_memoria() {
    let (mut mando, mut voces) = mezclador();
    let (mut entrada, mut voz) = microfono(Arc::new(Salud::default()), Arc::new(true.into())).unwrap();
    let mut limitador = Limitador::default();
    let mut bloque = [0.0; BLOQUE * 2];
    let paquete = [0.3; 960];
    // El filtro de ruido prepara sus tablas con el primer trozo de voz.
    entrada.escribir(&paquete);

    for vuelta in 0..4 * HZ / BLOQUE {
        // Sonidos cuya última copia queda en el mezclador: liberarlos allí sería el fallo.
        if vuelta % 3 == 0 {
            let muestras = vec![9_000; 2 * HZ / 5];
            mando.sonar(Arc::new(Sonido { id: vuelta as u128 % 50, muestras, ganancia: 1.0 }));
        }
        match vuelta % 97 {
            50 => mando.detener(7),
            96 => mando.cortar_todo(),
            _ => {}
        }
        // El micrófono se pierde un rato y vuelve.
        let hay_voz = !(300..400).contains(&vuelta);

        VIGILAR.set(true);
        if hay_voz && vuelta % 2 == 0 {
            entrada.escribir(&paquete);
        }
        voz.leer(&mut bloque).unwrap();
        voces.sumar(&mut bloque);
        limitador.procesar(&mut bloque);
        VIGILAR.set(false);
    }
    assert_eq!(CUENTA.get(), 0);
}
