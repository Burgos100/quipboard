//! Efectos que se aplican al cargar un sonido, antes de que suene. Todo a 48 kHz, estéreo intercalado.

use std::f32::consts::TAU;

use crate::importar::remuestrear;
use crate::{HZ, Res};

const RETRASO_ECO: usize = HZ / 4;
const REPETICIONES_ECO: usize = 5;
/// Lo que el eco alarga un sonido.
pub const COLA_ECO_MS: u32 = (RETRASO_ECO * REPETICIONES_ECO * 1_000 / HZ) as u32;

/// Cambia el tono y la velocidad por separado.
pub fn tono_y_velocidad(estereo: Vec<f32>, semitonos: f32, velocidad: f32) -> Res<Vec<f32>> {
    let tono = 2f32.powf(semitonos / 12.0);
    let estirado = estirar(estereo, tono / velocidad);
    // Leerlo como si estuviera grabado más rápido lo hace más agudo. Los pasos de 480 Hz evitan
    // transformadas enormes y desafinan menos de una décima de semitono.
    remuestrear(estirado, (tono * HZ as f32 / 480.0).round() as usize * 480)
}

/// Alarga (más de 1) o acorta sin tocar el tono: superpone trozos de 40 ms, cada uno elegido donde
/// mejor calza con el anterior (WSOLA).
fn estirar(estereo: Vec<f32>, factor: f32) -> Vec<f32> {
    const PASO: usize = HZ / 50;
    const BUSCAR: usize = HZ / 100;
    let frames = estereo.len() / 2;
    if (factor - 1.0).abs() < 0.001 || frames < PASO * 4 {
        // Un sonido de menos de 80 ms no tiene de dónde elegir: suena un poco más corto o largo.
        return estereo;
    }
    let mono: Vec<f32> = estereo.chunks_exact(2).map(|f| f[0] + f[1]).collect();
    let ultimo = frames - PASO * 2;
    let parecido = |a: usize, b: usize, salto: usize| {
        let (mut suma, mut energia) = (0.0, 1e-9);
        for i in (0..PASO).step_by(salto) {
            suma += mono[a + i] * mono[b + i];
            energia += mono[a + i] * mono[a + i];
        }
        suma / f32::sqrt(energia)
    };
    let mejor = |posibles: &mut dyn Iterator<Item = usize>, sigue: usize, salto: usize| {
        let puntos = posibles.map(|p| (p, parecido(p, sigue, salto)));
        puntos.max_by(|a, b| a.1.total_cmp(&b.1)).map_or(sigue, |p| p.0)
    };

    let largo = (frames as f32 * factor) as usize;
    let mut salida = vec![0.0; (largo + PASO * 2) * 2];
    let mut origen = 0;
    for inicio in (0..largo).step_by(PASO) {
        if inicio > 0 {
            let ideal = ((inicio as f32 / factor) as usize).min(ultimo);
            let sigue = (origen + PASO).min(ultimo);
            let (desde, hasta) = (ideal.saturating_sub(BUSCAR), (ideal + BUSCAR).min(ultimo));
            let cerca = mejor(&mut (desde..=hasta).step_by(4), sigue, 4);
            origen = mejor(&mut (cerca.saturating_sub(3)..=(cerca + 3).min(ultimo)), sigue, 2);
        }
        for i in 0..PASO * 2 {
            // Dos ventanas vecinas suman siempre 1; la primera no tiene vecina que la complete.
            let g = if inicio == 0 && i < PASO { 1.0 } else { 0.5 - 0.5 * (TAU * i as f32 / (PASO * 2) as f32).cos() };
            for c in 0..2 {
                salida[(inicio + i) * 2 + c] += estereo[(origen + i) * 2 + c] * g;
            }
        }
    }
    salida.truncate(largo * 2);
    salida
}

/// Distorsión: aplasta la onda, igual de fuerte en un audio bajo que en uno alto.
pub fn saturar(estereo: &mut [f32]) {
    let pico = estereo.iter().fold(0f32, |p, m| p.max(m.abs()));
    if pico > 0.0 {
        estereo.iter_mut().for_each(|m| *m = (*m / pico * 12.0).tanh() * 0.9);
    }
}

pub fn eco(estereo: &mut Vec<f32>) {
    estereo.resize(estereo.len() + RETRASO_ECO * REPETICIONES_ECO * 2, 0.0);
    for i in RETRASO_ECO * 2..estereo.len() {
        estereo[i] += estereo[i - RETRASO_ECO * 2] * 0.45;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn seno(hz: f32, frames: usize) -> Vec<f32> {
        (0..frames).flat_map(|i| [(i as f32 * TAU * hz / HZ as f32).sin() * 0.5; 2]).collect()
    }

    /// Frecuencia según los cruces por cero, sin contar los bordes.
    fn frecuencia(estereo: &[f32]) -> f32 {
        let medio: Vec<f32> = estereo.chunks_exact(2).map(|f| f[0]).collect();
        let medio = &medio[medio.len() / 4..medio.len() * 3 / 4];
        let cruces = medio.windows(2).filter(|v| v[0] <= 0.0 && v[1] > 0.0).count();
        cruces as f32 * HZ as f32 / medio.len() as f32
    }

    #[test]
    fn el_tono_y_la_velocidad_no_se_mezclan() {
        for (semitonos, velocidad) in [(12.0, 1.0), (-12.0, 1.0), (0.0, 2.0), (0.0, 0.5), (7.0, 1.5), (-5.0, 0.8)] {
            let r = tono_y_velocidad(seno(440.0, HZ * 2), semitonos, velocidad).unwrap();
            let caso = format!("{semitonos} semitonos, velocidad {velocidad}");
            let dura = r.len() as f32 / 2.0 / HZ as f32;
            assert!((dura - 2.0 / velocidad).abs() < 0.06, "{caso}: dura {dura}");
            let espera = 440.0 * 2f32.powf(semitonos / 12.0);
            assert!((frecuencia(&r) / espera - 1.0).abs() < 0.02, "{caso}: {} Hz", frecuencia(&r));
            // Los trozos calzan: sin huecos ni golpes de volumen.
            let picos = r[HZ / 5..r.len() - HZ / 5].chunks(960).map(|t| t.iter().fold(0f32, |p, m| p.max(m.abs())));
            assert!(picos.into_iter().all(|p| (0.4..0.6).contains(&p)), "{caso}");
        }
    }

    #[test]
    fn los_muy_cortos_y_los_mudos_no_fallan() {
        for frames in [0, 1, 100, 3_839, 3_840, 5_000] {
            for (s, v) in [(12.0, 0.5), (-12.0, 2.0), (3.0, 1.0)] {
                let mut r = tono_y_velocidad(vec![0.0; frames * 2], s, v).unwrap();
                saturar(&mut r);
                eco(&mut r);
                assert!(r.iter().all(|m| *m == 0.0));
            }
        }
    }

    #[test]
    fn el_eco_se_repite_cada_vez_mas_bajo() {
        let mut v = vec![0.0; 200];
        v[0] = 1.0;
        eco(&mut v);
        assert_eq!(v.len(), 200 + HZ / 4 * 5 * 2);
        assert_eq!((v[RETRASO_ECO * 2], v[RETRASO_ECO * 4]), (0.45, 0.45 * 0.45));
    }

    #[test]
    fn saturar_da_lo_mismo_con_audios_bajos_y_altos() {
        let mut alto = seno(200.0, HZ);
        let mut bajo: Vec<f32> = alto.iter().map(|m| m * 0.01).collect();
        saturar(&mut alto);
        saturar(&mut bajo);
        assert!(alto.iter().zip(&bajo).all(|(a, b)| (a - b).abs() < 0.001));
        assert!(alto.iter().all(|m| m.abs() <= 0.9));
    }
}
