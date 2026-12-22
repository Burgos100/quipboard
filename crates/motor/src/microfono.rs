//! Paso del micrófono al cable: dos dispositivos con relojes que nunca coinciden del todo.

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering::Relaxed};

use rtrb::{Consumer, Producer, RingBuffer};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Adjustable, FixedAsync, Resampler, Slip};

use crate::{BLOQUE, Bloque, Res};

/// Frames que se intentan mantener en cola (20 ms).
const OBJETIVO: usize = 960;
/// A partir de aquí se descarta lo más antiguo (60 ms).
const MAXIMO: usize = 2_880;
const CAPACIDAD: usize = 9_600;
/// Frames para apagar o encender la voz sin chasquido (2 ms).
const RAMPA: usize = 96;

#[derive(Default)]
pub struct Salud {
    /// Veces que faltó voz a tiempo. Cada una es un corte audible.
    pub cortes: AtomicU32,
    /// Veces que hubo que tirar voz atrasada.
    pub descartes: AtomicU32,
    pub cola_frames: AtomicU32,
    pub deriva_ppm: AtomicI32,
    /// Bits de un `f32` positivo: ordenados como enteros quedan en el mismo orden.
    pico: AtomicU32,
}

impl Salud {
    /// Pico de voz desde la última consulta, de 0 a 1.
    pub fn pico(&self) -> f32 {
        f32::from_bits(self.pico.swap(0, Relaxed))
    }
}

/// Lado del hilo que captura.
pub struct Entrada {
    cola: Producer<f32>,
    salud: Arc<Salud>,
}

/// Lado del hilo que escribe en el cable.
pub struct Microfono {
    cola: Consumer<f32>,
    salud: Arc<Salud>,
    slip: Slip<f32>,
    entrada: Vec<f32>,
    media: f64,
    llenando: bool,
    ultimo: [f32; 2],
}

pub fn microfono(salud: Arc<Salud>) -> Res<(Entrada, Microfono)> {
    let (tx, rx) = RingBuffer::new(CAPACIDAD * 2);
    let slip = Slip::new(BLOQUE, 2, FixedAsync::Output)?;
    let entrada = vec![0.0; slip.input_frames_max() * 2];
    let mic = Microfono {
        cola: rx,
        salud: salud.clone(),
        slip,
        entrada,
        media: OBJETIVO as f64,
        llenando: true,
        ultimo: [0.0; 2],
    };
    Ok((Entrada { cola: tx, salud }, mic))
}

impl Entrada {
    pub fn escribir(&mut self, muestras: &[f32]) {
        let pico = muestras.iter().fold(0.0f32, |p, m| p.max(m.abs())).min(1.0);
        self.salud.pico.fetch_max(pico.to_bits(), Relaxed);
        // Siempre frames completos: medio frame intercambiaría los canales.
        let n = muestras.len().min(self.cola.slots() & !1);
        if n < muestras.len() {
            self.salud.descartes.fetch_add(1, Relaxed);
        }
        let _ = self.cola.push_entire_slice(&muestras[..n]);
    }
}

impl Microfono {
    /// Deja un bloque de voz en `bloque`; silencio si no hay.
    pub fn leer(&mut self, bloque: &mut Bloque) -> Res<()> {
        let mut hay = self.cola.slots() / 2;
        let arrancando = self.llenando;
        if self.llenando {
            if hay < OBJETIVO {
                self.apagar(bloque);
                return Ok(());
            }
            self.llenando = false;
            self.media = OBJETIVO as f64;
        }
        if hay > MAXIMO {
            self.cola.read_chunk((hay - OBJETIVO) * 2)?.commit_all();
            self.salud.descartes.fetch_add(1, Relaxed);
            hay = OBJETIVO;
            self.media = OBJETIVO as f64;
        }
        let n = self.slip.input_frames_next();
        if hay < n {
            self.llenando = true;
            self.salud.cortes.fetch_add(1, Relaxed);
            self.apagar(bloque);
            return Ok(());
        }
        self.cola.pop_entire_slice(&mut self.entrada[..n * 2])?;
        let entrada = InterleavedSlice::new(&self.entrada[..], 2, n)?;
        let mut salida = InterleavedSlice::new_mut(&mut bloque[..], 2, BLOQUE)?;
        self.slip.process_into_buffer(&entrada, &mut salida, None)?;
        if arrancando {
            for (i, f) in bloque.chunks_exact_mut(2).take(RAMPA).enumerate() {
                f[0] *= i as f32 / RAMPA as f32;
                f[1] *= i as f32 / RAMPA as f32;
            }
        }
        self.ultimo = [bloque[BLOQUE * 2 - 2], bloque[BLOQUE * 2 - 1]];

        // Cola más llena de lo previsto -> relación menor que 1 -> se consume más.
        self.media += (hay as f64 - self.media) * 0.01;
        let relacion = (1.0 - (self.media - OBJETIVO as f64) * 3e-6).clamp(0.998, 1.002);
        self.slip.set_resample_ratio(relacion, false)?;
        self.salud.cola_frames.store(self.media as u32, Relaxed);
        self.salud.deriva_ppm.store(((relacion - 1.0) * 1e6) as i32, Relaxed);
        Ok(())
    }

    /// Baja desde la última muestra hasta el silencio.
    fn apagar(&mut self, bloque: &mut Bloque) {
        for (i, f) in bloque.chunks_exact_mut(2).enumerate() {
            let g = RAMPA.saturating_sub(i + 1) as f32 / RAMPA as f32;
            f[0] = self.ultimo[0] * g;
            f[1] = self.ultimo[1] * g;
        }
        self.ultimo = [0.0; 2];
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::HZ;

    /// Una hora virtual con relojes distintos: ni cortes ni descartes.
    #[test]
    fn la_deriva_se_corrige() {
        for ppm in [-200.0, 200.0] {
            let salud = Arc::new(Salud::default());
            let (mut tx, mut mic) = microfono(salud.clone()).unwrap();
            let mut bloque = [0.0; BLOQUE * 2];
            let mut pendiente = 0.0;
            for _ in 0..(3600 * HZ / BLOQUE) {
                pendiente += BLOQUE as f64 * (1.0 + ppm / 1e6);
                while pendiente >= 480.0 {
                    tx.escribir(&[0.1; 960]);
                    pendiente -= 480.0;
                }
                mic.leer(&mut bloque).unwrap();
            }
            assert_eq!(salud.cortes.load(Relaxed), 0, "{ppm} ppm");
            assert_eq!(salud.descartes.load(Relaxed), 0, "{ppm} ppm");
        }
    }

    #[test]
    fn perder_y_recuperar_el_microfono_no_chasquea() {
        let salud = Arc::new(Salud::default());
        let (mut tx, mut mic) = microfono(salud.clone()).unwrap();
        let mut bloque = [0.0; BLOQUE * 2];
        let mut anterior = 0.0f32;
        let mut oido = 0.0f32;
        for i in 0..100 {
            if !(30..60).contains(&i) {
                tx.escribir(&[0.5; BLOQUE * 2]);
            }
            mic.leer(&mut bloque).unwrap();
            for v in bloque.iter().step_by(2) {
                assert!((v - anterior).abs() < 0.01, "salto en el bloque {i}");
                anterior = *v;
            }
            oido = anterior;
        }
        assert_eq!(oido, 0.5);
        assert_eq!(salud.cortes.load(Relaxed), 1);
    }

    #[test]
    fn el_pico_se_mide_y_se_reinicia() {
        let salud = Arc::new(Salud::default());
        let (mut tx, _mic) = microfono(salud.clone()).unwrap();
        for v in [0.1, -0.6, 0.3] {
            tx.escribir(&[v; 4]);
        }
        assert_eq!([salud.pico(), salud.pico()], [0.6, 0.0]);
        tx.escribir(&[-3.0, 0.0]);
        assert_eq!(salud.pico(), 1.0);
    }

    #[test]
    fn el_atraso_se_descarta() {
        let salud = Arc::new(Salud::default());
        let (mut tx, mut mic) = microfono(salud.clone()).unwrap();
        tx.escribir(&vec![0.5; CAPACIDAD * 2 + 100]);
        mic.leer(&mut [0.0; BLOQUE * 2]).unwrap();
        assert!(mic.cola.slots() / 2 <= OBJETIVO);
        assert_eq!(salud.descartes.load(Relaxed), 2);
    }
}
