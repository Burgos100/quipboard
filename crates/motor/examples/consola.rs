//! El motor a mano, mientras no hay ventana:
//! cargo run --release -p motor --example consola -- sonido1.mp3 sonido2.wav

use std::io::{BufRead, stdin};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use motor::importar::{db_a_lineal, importar};
use motor::mezclador::Sonido;
use motor::salida::{Monitor, SalidaCable};
use motor::{AlRepetir, Motor, Res};

fn main() -> Res<()> {
    let mut rutas: Vec<String> = std::env::args().skip(1).collect();
    if rutas.is_empty() {
        rutas = ["tada", "chimes", "Ring05"].map(|n| format!(r"C:\Windows\Media\{n}.wav")).into();
    }
    let mut sonidos = Vec::new();
    for ruta in &rutas {
        match importar(Path::new(ruta)) {
            Ok(i) => {
                let ganancia = db_a_lineal(i.ganancia_db);
                println!("  {}: {ruta} ({:+.1} dB)", sonidos.len() + 1, i.ganancia_db);
                let id = sonidos.len() as u128;
                sonidos.push(Arc::new(Sonido { id, muestras: i.muestras, ganancia }));
            }
            Err(e) => eprintln!("  {ruta}: {e}"),
        }
    }

    let cable = SalidaCable::new(None);
    let salud = cable.salud();
    let mut motor = Motor::new(Some(Monitor::new(None)), Box::new(cable))?;
    motor.volumen_para_mi(0.5);
    std::thread::sleep(Duration::from_millis(500));
    println!("\nnúmero: sonar | s: superponer el 1 | c: cortar todo | Enter: estado | q: salir");
    for linea in stdin().lock().lines() {
        let linea = linea?;
        match linea.trim() {
            "q" => break,
            "c" => motor.cortar_todo(),
            "s" => sonidos.iter().take(1).for_each(|s| motor.sonar(s, AlRepetir::Superponer)),
            "" => {
                let monitor = motor.monitor().unwrap();
                println!("  para los demás: {:?}", motor.estado_para_los_demas());
                println!("  para mí: {:?} {:?}", monitor.estado(), monitor.dispositivo());
                println!(
                    "  voz: {} cortes, {} descartes, cola {:.1} ms",
                    salud.cortes.load(Relaxed),
                    salud.descartes.load(Relaxed),
                    salud.cola_frames.load(Relaxed) as f32 / 48.0
                );
            }
            n => match n.parse::<usize>().ok().and_then(|n| sonidos.get(n.wrapping_sub(1))) {
                Some(s) => motor.sonar(s, AlRepetir::Reiniciar),
                None => println!("  no entiendo «{n}»"),
            },
        }
    }
    Ok(())
}
