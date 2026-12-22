//! Comprueba el motor con VB-CABLE de verdad: envía un tono y analiza lo que sale por el otro lado.
//! No suena en los auriculares, pero lo oiría quien te escuche por CABLE Output.
//! cargo run --release -p motor --example verificar

use std::collections::VecDeque;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

use motor::mezclador::Sonido;
use motor::salida::{EstadoSalida, SalidaCable};
use motor::{AlRepetir, HZ, Motor, Res, iniciar_com};
use wasapi::{DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};

const NIVEL: f32 = 0.25;
const SEGUNDOS: usize = 6;

/// Graba CABLE Output (canal izquierdo) hasta que `salir` sea cierto.
fn grabar(salir: &AtomicBool) -> Res<Vec<f32>> {
    iniciar_com().ok()?;
    let e = DeviceEnumerator::new()?;
    let dispositivo = e
        .get_device_collection(Direction::Capture)?
        .into_iter()
        .flatten()
        .find(|d| d.get_friendlyname().is_ok_and(|n| n.contains("VB-Audio")))
        .ok_or("no está CABLE Output")?;
    let mut cliente = dispositivo.get_iaudioclient()?;
    let formato = WaveFormat::new(32, 32, SampleType::Float, HZ, 2, None);
    let modo = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
    cliente.initialize_client(&formato, Direction::Capture, modo, None)?;
    let evento = cliente.set_get_eventhandle()?;
    let lector = cliente.get_audiocaptureclient()?;
    let mut bytes = VecDeque::new();
    cliente.start_stream()?;
    while !salir.load(Relaxed) {
        let _ = evento.wait_for_event(200);
        while lector.get_next_packet_size()?.unwrap_or(0) > 0 {
            lector.read_from_device_to_deque(&mut bytes)?;
        }
    }
    let b = bytes.make_contiguous();
    Ok(b.chunks_exact(8).map(|f| f32::from_le_bytes([f[0], f[1], f[2], f[3]])).collect())
}

/// Tramos de 10 ms, de principio a fin del tono, en los que el tono falta.
fn huecos(audio: &[f32]) -> (usize, usize) {
    let suena: Vec<bool> = audio
        .chunks_exact(HZ / 100)
        .map(|c| {
            let onda = |f: fn(f32) -> f32| {
                c.iter().enumerate().map(|(i, m)| m * f(TAU * i as f32 / 48.0)).sum::<f32>()
            };
            onda(f32::sin).hypot(onda(f32::cos)) * 2.0 / c.len() as f32 > NIVEL / 2.0
        })
        .collect();
    let a = suena.iter().position(|s| *s).unwrap_or(0);
    let b = suena.iter().rposition(|s| *s).unwrap_or(0);
    (b - a, suena[a..=b.max(a)].iter().filter(|s| !**s).count())
}

fn main() -> Res<()> {
    let cable = SalidaCable::new(None);
    let (salud, reabrir) = (cable.salud(), cable.reabrir());
    let mut motor = Motor::new(None, Box::new(cable))?;
    std::thread::sleep(Duration::from_secs(1));
    if motor.estado_para_los_demas() != EstadoSalida::Activa {
        return Err(format!("estado: {:?}", motor.estado_para_los_demas()).into());
    }

    let muestras = (0..SEGUNDOS * HZ)
        .flat_map(|i| [((TAU * (i % 48) as f32 / 48.0).sin() * NIVEL * 32_767.0) as i16; 2])
        .collect();
    let tono = Arc::new(Sonido { id: 1, muestras, ganancia: 1.0 });
    let probar = |motor: &mut Motor, en_medio: &dyn Fn()| -> Res<(usize, usize)> {
        let salir = AtomicBool::new(false);
        std::thread::scope(|s| {
            let g = s.spawn(|| grabar(&salir));
            std::thread::sleep(Duration::from_millis(300));
            motor.sonar(&tono, AlRepetir::Reiniciar);
            std::thread::sleep(Duration::from_secs(SEGUNDOS as u64 / 2));
            en_medio();
            std::thread::sleep(Duration::from_millis(SEGUNDOS as u64 * 500 + 700));
            salir.store(true, Relaxed);
            Ok(huecos(&g.join().map_err(|_| "falló la grabación")??))
        })
    };

    let (largo, faltan) = probar(&mut motor, &|| {})?;
    let (cortes, descartes) = (salud.cortes.load(Relaxed), salud.descartes.load(Relaxed));
    println!("normal:     {largo}0 ms de tono, {faltan}0 ms perdidos");
    println!("            voz: {cortes} cortes, {descartes} descartes");
    let normal = largo.abs_diff(SEGUNDOS * 100) < 5 && faltan == 0 && cortes + descartes == 0;

    let (_, faltan) = probar(&mut motor, &reabrir)?;
    let estado = motor.estado_para_los_demas();
    println!("reabriendo: {faltan}0 ms perdidos, estado final {estado:?}");
    if normal && faltan < 100 && estado == EstadoSalida::Activa {
        println!("BIEN");
        Ok(())
    } else {
        Err("el motor no pasó la verificación".into())
    }
}
