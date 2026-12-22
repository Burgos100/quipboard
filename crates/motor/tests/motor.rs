//! El motor completo sin ningún dispositivo de audio.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use motor::importar::{db_a_lineal, importar, importar_datos};
use motor::mezclador::{Id, Sonido};
use motor::salida::SalidaPrueba;
use motor::{AlRepetir, BLOQUE, HZ, Motor};

fn motor() -> (Motor, SalidaPrueba) {
    let salida = SalidaPrueba::default();
    (Motor::new(None, Box::new(salida.clone())).unwrap(), salida)
}

fn constante(id: Id, nivel: f32, frames: usize) -> Arc<Sonido> {
    let muestras = vec![(nivel * 32_768.0) as i16; frames * 2];
    Arc::new(Sonido { id, muestras, ganancia: 1.0 })
}

/// Nivel al que se estabiliza la salida.
fn nivel(salida: &SalidaPrueba) -> f32 {
    *salida.avanzar(6).last().unwrap()
}

#[test]
fn los_tres_modos_de_repetir() {
    let s = constante(1, 0.25, HZ * 10);
    for (modo, esperado) in [
        (AlRepetir::Reiniciar, 0.25),
        (AlRepetir::Superponer, 0.5),
        (AlRepetir::Detener, 0.0),
    ] {
        let (mut m, salida) = motor();
        m.sonar(&s, modo);
        assert_eq!(nivel(&salida), 0.25);
        assert!(m.progreso(1).is_some());
        m.sonar(&s, modo);
        assert_eq!(nivel(&salida), esperado, "{modo:?}");
        m.cortar_todo();
        assert_eq!(nivel(&salida), 0.0);
        assert!(m.progreso(1).is_none());
    }
}

/// 32 voces: nunca satura, y cuesta menos del 3 % de un solo núcleo.
#[test]
fn treinta_y_dos_voces() {
    let (mut m, salida) = motor();
    for id in 0..32 {
        m.sonar(&constante(id, 0.9, HZ * 21), AlRepetir::Reiniciar);
    }
    let inicio = Instant::now();
    let audio = salida.avanzar(20 * HZ / BLOQUE);
    let tardo = inicio.elapsed();
    assert!(audio.iter().all(|m| m.abs() <= motor::limitador::TECHO));
    println!("20 s de 32 voces en {tardo:?}");
    assert!(tardo < Duration::from_millis(600), "{tardo:?}");
}

fn datos(nombre: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos").join(nombre)
}

/// Cada archivo es un tono de 440 Hz de un segundo, solo en el canal izquierdo.
#[test]
fn importa_cada_formato() {
    for nombre in ["tono.wav", "tono.mp3", "tono.flac", "tono.ogg", "tono.opus", "tono.m4a"] {
        let i = importar(&datos(nombre)).unwrap_or_else(|e| panic!("{nombre}: {e}"));
        let frames = i.muestras.len() / 2;
        assert!(frames.abs_diff(HZ) < 4_000, "{nombre}: {frames} frames");
        let medio = &i.muestras[HZ / 2..HZ / 2 + HZ];
        let cruces = medio
            .chunks_exact(2)
            .zip(medio[2..].chunks_exact(2))
            .filter(|(a, b)| a[0] < 0 && b[0] >= 0)
            .count();
        assert!((218..=222).contains(&cruces), "{nombre}: {} Hz", cruces * 2);
        let derecho = medio.chunks_exact(2).map(|f| f[1].unsigned_abs()).max().unwrap();
        assert!(derecho < 500, "{nombre}: canales mezclados ({derecho})");
        assert!(i.ganancia_db.is_finite());
    }
}

/// Lo que llega de Discord no tiene nombre ni extensión.
#[test]
fn importa_desde_memoria() {
    for nombre in ["tono.mp3", "tono.opus"] {
        let bytes = std::fs::read(datos(nombre)).unwrap();
        let archivo = importar(&datos(nombre)).unwrap();
        assert!(importar_datos(bytes.clone()).unwrap().muestras == archivo.muestras, "{nombre}");
        // Cortado o alterado: puede fallar, pero no caerse.
        for i in (40..bytes.len()).step_by(97) {
            let mut roto = bytes[..bytes.len() - i / 2].to_vec();
            if let Some(b) = roto.get_mut(i) {
                *b ^= 0xff;
            }
            let _ = importar_datos(roto);
        }
    }
    assert!(importar_datos(vec![]).is_err());
}

#[test]
fn mono_suena_en_los_dos_lados() {
    let i = importar(&datos("mono.wav")).unwrap();
    assert!(i.muestras.chunks_exact(2).all(|f| f[0] == f[1]));
    assert!(i.muestras.iter().any(|m| *m > 1_000));
}

#[test]
fn los_archivos_malos_dan_un_error_legible() {
    for nombre in ["falso.mp3", "vacio.wav", "no-existe.wav"] {
        let e = importar(&datos(nombre)).err().unwrap_or_else(|| panic!("{nombre} no falló"));
        println!("{nombre}: {e}");
    }
    // Cortado a la mitad: se conserva lo que se pudo leer.
    let i = importar(&datos("cortado.mp3")).unwrap();
    assert!((HZ / 4..HZ * 3 / 4).contains(&(i.muestras.len() / 2)));
}

/// Un clip muy bajo y otro muy alto salen a un nivel parecido.
#[test]
fn volumen_parejo_de_punta_a_punta() {
    let potencia = |nombre| {
        let i = importar(&datos(nombre)).unwrap();
        let ganancia = db_a_lineal(i.ganancia_db);
        let (mut m, salida) = motor();
        m.sonar(&Arc::new(Sonido { id: 1, muestras: i.muestras, ganancia }), AlRepetir::Reiniciar);
        let a = salida.avanzar(100);
        10.0 * (a.iter().map(|m| m * m).sum::<f32>() / a.len() as f32).log10()
    };
    let (bajo, alto) = (potencia("bajo.flac"), potencia("alto.flac"));
    assert!((bajo - alto).abs() < 1.0, "{bajo} dB y {alto} dB");
}
