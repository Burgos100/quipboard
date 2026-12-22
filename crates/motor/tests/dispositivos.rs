//! Con dispositivos reales pero en silencio: no molesta a quien esté en una llamada.
//! cargo test -p motor --test dispositivos -- --ignored --nocapture

use std::thread::sleep;
use std::time::{Duration, Instant};

use motor::Motor;
use motor::salida::{EstadoSalida, Monitor, SalidaCable};

#[test]
#[ignore = "necesita VB-CABLE y una salida de audio"]
fn abre_y_reabre_en_silencio() {
    // Un micrófono inexistente: los sonidos deben poder salir igual, sin pasar a otro micrófono.
    let cable = SalidaCable::new(Some("no-existe".into()));
    let reabrir = cable.reabrir();
    // Unos auriculares inexistentes: se usa la salida predeterminada.
    let monitor = Monitor::new(Some("no-existe".into()));
    let motor = Motor::new(Some(monitor), Box::new(cable)).unwrap();
    let listo = || {
        motor.estado_para_los_demas() == EstadoSalida::SinMicrofono
            && motor.monitor().unwrap().estado() == EstadoSalida::Activa
    };
    for vuelta in 0..5 {
        let inicio = Instant::now();
        while !listo() {
            assert!(inicio.elapsed() < Duration::from_secs(3), "vuelta {vuelta}");
            sleep(Duration::from_millis(5));
        }
        println!("vuelta {vuelta}: listo en {:?}", inicio.elapsed());
        sleep(Duration::from_millis(500));
        assert!(listo(), "no se mantuvo abierto");
        reabrir();
        sleep(Duration::from_millis(20));
    }
    println!("auriculares: {:?}", motor.monitor().unwrap().dispositivo());
    let inicio = Instant::now();
    drop(motor);
    assert!(inicio.elapsed() < Duration::from_secs(3), "tardó en cerrarse");
}
