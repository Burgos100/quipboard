//! Prueba de punta a punta: se graba lo que oirían los demás y se busca la voz y un sonido conocido.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use crate::dispositivos::cable_como_microfono;
use crate::flujo::Flujo;
use crate::mezclador::Sonido;
use crate::{HZ, Res};

const NOTAS: [f32; 2] = [880.0, 1_320.0];
const NIVEL: f32 = 0.5;
/// Primero se habla; la campana suena después.
pub const HABLAR: Duration = Duration::from_millis(3_000);
const TOTAL: Duration = Duration::from_millis(4_500);
/// 100 ms.
const VENTANA: usize = HZ / 10;

/// Dos notas de 300 ms, con los bordes suavizados.
pub fn campana() -> Sonido {
    let n = HZ * 3 / 10;
    let nota = |hz: f32| {
        (0..n).flat_map(move |i| {
            let borde = (i.min(n - i) as f32 / 480.0).min(1.0);
            [((TAU * hz * i as f32 / HZ as f32).sin() * NIVEL * borde * 32_767.0) as i16; 2]
        })
    };
    Sonido { id: 0, muestras: NOTAS.into_iter().flat_map(nota).collect(), ganancia: 1.0 }
}

/// Graba CABLE Output. Quien llama hace sonar la campana al pasar `HABLAR`.
pub fn grabar() -> Res<Vec<f32>> {
    let d = cable_como_microfono().ok_or("No se encuentra «CABLE Output».")?;
    let mut audio = Vec::with_capacity(HZ * 10);
    let inicio = Instant::now();
    Flujo::new().capturar(&d.id, &|| inicio.elapsed() < TOTAL, &mut |m| audio.extend(m))?;
    Ok(audio)
}

#[derive(Debug, PartialEq)]
pub struct Resultado {
    pub voz: bool,
    pub sonido: bool,
}

/// `volumen` es el que tienen los sonidos para los demás, de 0 a 1.
pub fn analizar(estereo: &[f32], volumen: f32) -> Resultado {
    let mono: Vec<f32> = estereo.chunks_exact(2).map(|f| (f[0] + f[1]) / 2.0).collect();
    let corte = (HABLAR.as_millis() as usize * HZ / 1_000).min(mono.len());
    let (hablando, despues) = mono.split_at(corte);

    // La voz sube y baja; un ruido de fondo constante, no. El primer instante aún se está abriendo.
    let mut niveles: Vec<f32> = hablando
        .chunks_exact(VENTANA)
        .skip(3)
        .map(|v| (v.iter().map(|m| m * m).sum::<f32>() / v.len() as f32).sqrt())
        .collect();
    niveles.sort_by(f32::total_cmp);
    let voz = match niveles[..] {
        [bajo, .., alto] => alto > 0.008 && alto > bajo * 4.0,
        _ => false,
    };

    // Amplio a propósito: Windows puede tener bajado el volumen del cable.
    let minimo = (NIVEL * volumen * 0.25).max(0.002);
    let suena = |hz: f32| {
        despues
            .chunks_exact(VENTANA)
            .filter(|v| {
                let onda = |f: fn(f32) -> f32| {
                    let paso = TAU * hz / HZ as f32;
                    v.iter().enumerate().map(|(i, m)| m * f(paso * i as f32)).sum::<f32>()
                };
                onda(f32::sin).hypot(onda(f32::cos)) * 2.0 / v.len() as f32 > minimo
            })
            .count()
            >= 2
    };
    Resultado { voz, sonido: volumen > 0.0 && NOTAS.into_iter().all(suena) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Ruido repetible, entre -1 y 1.
    fn ruido(n: usize) -> impl Iterator<Item = f32> {
        let mut x = 1u32;
        (0..n).map(move |_| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            x as f32 / u32::MAX as f32 * 2.0 - 1.0
        })
    }

    fn grabacion(voz: f32, volumen: f32) -> Vec<f32> {
        let campana = campana().muestras;
        let desde = HZ * 32 / 10;
        ruido(HZ * 45 / 10)
            .enumerate()
            .flat_map(|(i, r)| {
                let silaba = (i / (HZ / 4)) % 2 == 0;
                let habla = if silaba { r * voz } else { 0.0 };
                let c = i.checked_sub(desde).and_then(|i| campana.get(i * 2)).map_or(0, |m| *m);
                [r * 0.002 + habla + c as f32 / 32_768.0 * volumen; 2]
            })
            .collect()
    }

    #[test]
    fn distingue_lo_que_falta() {
        for (voz, volumen) in [(0.1, 0.64), (0.0, 0.64), (0.1, 0.0), (0.0, 0.0), (0.3, 0.1)] {
            let r = analizar(&grabacion(voz, volumen), 0.64);
            // 0.1 cuando se esperaba 0.64: el cable está casi en silencio en Windows.
            assert_eq!(r, Resultado { voz: voz > 0.0, sonido: volumen > 0.5 }, "{voz} {volumen}");
        }
    }

    #[test]
    fn hablar_encima_o_no_grabar_nada_no_confunde() {
        // Un ruido constante no es voz.
        let constante: Vec<f32> = ruido(HZ * 9).map(|r| r * 0.05).collect();
        assert_eq!(analizar(&constante, 0.64), Resultado { voz: false, sonido: false });
        assert_eq!(analizar(&[], 0.64), Resultado { voz: false, sonido: false });
        assert!(analizar(&grabacion(0.4, 0.64), 0.64).sonido);
    }
}
