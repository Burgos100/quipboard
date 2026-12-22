//! Limitador con anticipación: baja el volumen justo antes de un pico en vez de recortarlo.

use std::collections::VecDeque;

/// -1 dBFS.
pub const TECHO: f32 = 0.891_250_9;
/// Anticipación: 2 ms a 48 kHz.
const N: usize = 96;
/// Cuánto se recupera la ganancia por frame (unos 80 ms).
const RECUPERACION: f32 = 0.000_26;

pub struct Limitador {
    retraso: [[f32; 2]; N],
    /// Ganancias de los últimos `N` frames, cuya media suaviza la bajada.
    ventana: [f32; N],
    suma: f64,
    /// Candidatos a mínimo de los últimos `N` frames, en orden creciente.
    minimos: VecDeque<(u64, f32)>,
    n: u64,
    envolvente: f32,
}

impl Default for Limitador {
    fn default() -> Self {
        Self {
            retraso: [[0.0; 2]; N],
            ventana: [1.0; N],
            suma: N as f64,
            minimos: VecDeque::with_capacity(N + 1),
            n: 0,
            envolvente: 1.0,
        }
    }
}

impl Limitador {
    /// Procesa estéreo intercalado. Retrasa la señal `N - 1` frames.
    pub fn procesar(&mut self, bloque: &mut [f32]) {
        for frame in bloque.chunks_exact_mut(2) {
            // Un dispositivo defectuoso no debe envenenar la media con NaN.
            let entrada = [frame[0], frame[1]].map(|m| if m.is_finite() { m } else { 0.0 });
            let pico = entrada[0].abs().max(entrada[1].abs());
            let g = if pico > TECHO { TECHO / pico } else { 1.0 };

            while self.minimos.back().is_some_and(|m| m.1 >= g) {
                self.minimos.pop_back();
            }
            self.minimos.push_back((self.n, g));
            if self.minimos[0].0 + N as u64 <= self.n {
                self.minimos.pop_front();
            }
            let minimo = self.minimos[0].1;
            self.envolvente = if minimo < self.envolvente {
                minimo
            } else {
                self.envolvente + (minimo - self.envolvente) * RECUPERACION
            };

            let i = self.n as usize % N;
            self.suma += (self.envolvente - self.ventana[i]) as f64;
            self.ventana[i] = self.envolvente;
            self.retraso[i] = entrada;
            let salida = self.retraso[(i + 1) % N];
            let ganancia = (self.suma / N as f64) as f32;
            for (f, s) in frame.iter_mut().zip(salida) {
                *f = (s * ganancia).clamp(-TECHO, TECHO);
            }
            self.n += 1;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn no_toca_lo_que_cabe() {
        let entrada: Vec<f32> = (0..2_000).map(|i| (i as f32 * 0.1).sin() * 0.8).collect();
        let mut salida = entrada.clone();
        Limitador::default().procesar(&mut salida);
        assert_eq!(salida[(N - 1) * 2..], entrada[..entrada.len() - (N - 1) * 2]);
    }

    #[test]
    fn nunca_supera_el_techo_ni_recorta() {
        // Ruido fuerte con impulsos enormes.
        let mut x = 1u32;
        let mut v: Vec<f32> = (0..96_000)
            .map(|i| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let ruido = (x as f32 / u32::MAX as f32 - 0.5) * 6.0;
                if i % 7_001 == 0 { 40.0 } else { ruido }
            })
            .collect();
        Limitador::default().procesar(&mut v);
        assert!(v.iter().all(|m| m.abs() <= TECHO));

        // Un seno que satura debe seguir siendo un seno, no una onda cuadrada.
        let mut seno: Vec<f32> = (0..48_000)
            .flat_map(|i| [(i as f32 * std::f32::consts::TAU / 48.0).sin() * 4.0; 2])
            .collect();
        Limitador::default().procesar(&mut seno);
        let final_ = &seno[48_000..];
        let rms = (final_.iter().map(|m| m * m).sum::<f32>() / final_.len() as f32).sqrt();
        assert!((rms / TECHO - 0.707).abs() < 0.01, "{}", rms / TECHO);
    }

    #[test]
    fn un_nan_no_lo_rompe() {
        let mut l = Limitador::default();
        l.procesar(&mut [f32::NAN, f32::INFINITY]);
        let mut v = [0.5; 400];
        l.procesar(&mut v);
        assert_eq!(v[399], 0.5);
    }
}
