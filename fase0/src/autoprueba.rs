//! Comprueba la cadena completa sin amigos ni auriculares: graba CABLE Output y lo analiza.

use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{scope, sleep};
use std::time::Duration;

use wasapi::Direction;

use crate::anillo::Anillo;
use crate::audio::*;

/// Tono propio: debe llegar al cable y NO aparecer en la captura del PC.
const PROPIO: f32 = 1_000.0;
/// Tono de `fase0 tono`, otro proceso: SÍ debe aparecer en la captura.
pub const AJENO: f32 = 1_700.0;
const VOLUMEN: f32 = 0.25;

pub fn tono(hz: f32, segundos: usize) -> Vec<f32> {
    (0..segundos * HZ)
        .flat_map(|i| [(TAU * hz * (i % HZ) as f32 / HZ as f32).sin() * VOLUMEN; 2])
        .collect()
}

/// Amplitud de `hz` en un bloque mono (Goertzel).
fn amplitud(mono: &[f32], hz: f32) -> f32 {
    let k = 2.0 * (TAU * hz / HZ as f32).cos();
    let (mut a, mut b) = (0.0, 0.0);
    for m in mono {
        (a, b) = (m + k * a - b, a);
    }
    (a * a + b * b - k * a * b).max(0.0).sqrt() * 2.0 / mono.len() as f32
}

fn mono(estereo: &[f32]) -> Vec<f32> {
    estereo.iter().step_by(2).copied().collect()
}

/// Audio continuo y el instante de su primera muestra.
#[derive(Default)]
struct Grabacion {
    inicio: Option<u64>,
    mono: Vec<f32>,
}

impl Grabacion {
    fn escribir(&mut self, muestras: &[f32], marca: u64) {
        self.inicio.get_or_insert(marca);
        self.mono.extend(muestras.iter().step_by(2));
    }

    fn desde(&self, t: u64, frames: usize) -> Option<&[f32]> {
        let i = t.checked_sub(self.inicio?)? as usize * HZ / 10_000_000;
        self.mono.get(i..i + frames)
    }
}

/// Retraso en ms de `cable` respecto de `directo` y parecido (0 a 1) en ese punto.
fn retraso(directo: &[f32], cable: &[f32]) -> (f32, f32) {
    let energia = |v: &[f32]| v.iter().map(|m| m * m).sum::<f32>();
    let e = energia(directo);
    let (lag, parecido) = (0..=cable.len() - directo.len())
        .map(|lag| {
            let tramo = &cable[lag..lag + directo.len()];
            let suma: f32 = directo.iter().zip(tramo).map(|(a, b)| a * b).sum();
            (lag, suma / (e * energia(tramo)).sqrt().max(1e-12))
        })
        .fold((0, 0.0), |mejor, x| if x.1 > mejor.1 { x } else { mejor });
    (lag as f32 * 1000.0 / HZ as f32, parecido)
}

pub fn ejecutar(segundos: usize, filtro_mic: Option<&str>) -> Res<()> {
    let entrada = cable(Direction::Render)?;
    let salida = cable(Direction::Capture)?;
    let mic = real(Direction::Capture, filtro_mic)?;
    println!("Micrófono: {}\nCable:     {} -> {}", mic.nombre, entrada.nombre, salida.nombre);

    let sonido = tono(PROPIO, segundos);
    let control = Control::default();
    let fin_grabacion = AtomicBool::new(false);
    let salud = Arc::new(Salud::default());
    let (mut tx, rx) = cola_microfono();
    let lector = Microfono::new(rx, salud.clone())?;
    let directo = Mutex::new(Grabacion::default());
    let del_cable = Mutex::new(Grabacion::default());
    let anillo = Mutex::new(Anillo::new());

    let mut t_medida = 0;
    let mut voz_antes = (0, 0);
    let mut captura = Vec::new();
    let mut i_tono = 0;
    scope(|s| -> Res<()> {
        let hilos = [
            s.spawn(|| {
                capturar(|| cliente_de(&mic.id), &control.salir, |m, t| {
                    encolar(&mut tx, m, &salud);
                    directo.lock().unwrap().escribir(m, t);
                })
            }),
            s.spawn(|| reproducir(&entrada.id, &sonido, 1.0, Some(lector), &control)),
            s.spawn(|| {
                capturar(|| cliente_de(&salida.id), &fin_grabacion, |m, t| {
                    del_cable.lock().unwrap().escribir(m, t)
                })
            }),
            s.spawn(|| {
                capturar(cliente_loopback, &control.salir, |m, t| {
                    anillo.lock().unwrap().escribir(m, t)
                })
            }),
        ];
        println!("Grabando el micrófono 4 s para medir el retraso (habla o da una palmada)...");
        sleep(Duration::from_secs(1));
        t_medida = ahora();
        sleep(Duration::from_secs(3));
        voz_antes = (salud.cortes.load(Relaxed), salud.descartes.load(Relaxed));
        println!("Enviando un tono por el cable durante {segundos} s...");
        i_tono = del_cable.lock().unwrap().mono.len();
        control.disparo.fetch_add(1, Relaxed);
        sleep(Duration::from_secs(segundos as u64));
        captura = anillo.lock().unwrap().copiar(ahora());
        // El cable retiene un poco: se sigue grabando tras el final del tono.
        sleep(Duration::from_millis(500));
        control.salir.store(true, Relaxed);
        fin_grabacion.store(true, Relaxed);
        for h in hilos {
            h.join().map_err(|_| "un hilo de audio falló")??;
        }
        Ok(())
    })?;

    let directo = directo.into_inner().unwrap();
    let del_cable = del_cable.into_inner().unwrap();
    let mut fallos = 0;
    let mut informe = |bien: bool, texto: String| {
        println!("[{}] {texto}", if bien { "BIEN " } else { "FALLA" });
        fallos += !bien as u32;
    };

    println!();
    // 1. El tono llega entero: se mira cada tramo de 10 ms entre el primero y el último.
    let niveles: Vec<f32> = del_cable.mono[i_tono.min(del_cable.mono.len())..]
        .chunks_exact(HZ / 100)
        .map(|c| amplitud(c, PROPIO))
        .collect();
    let suena = |a: &f32| *a > VOLUMEN * 0.5;
    let primero = niveles.iter().position(suena).unwrap_or(0);
    let ultimo = niveles.iter().rposition(suena).unwrap_or(0);
    let huecos = niveles[primero..=ultimo.max(primero)].iter().filter(|a| !suena(a)).count();
    let duracion = (ultimo - primero) as f32 / 100.0;
    informe(
        (duracion - segundos as f32).abs() < 0.1 && huecos == 0,
        format!("sonido en el cable: {duracion:.2} s de {segundos} s, {huecos} tramos cortados"),
    );

    // 2. La voz pasa sin cortes una vez arrancada.
    let cortes = salud.cortes.load(Relaxed) - voz_antes.0;
    let descartes = salud.descartes.load(Relaxed) - voz_antes.1;
    informe(
        cortes == 0 && descartes == 0,
        format!(
            "voz: {cortes} cortes, {descartes} descartes, cola {:.1} ms, corrección {} ppm (arranque: {} y {})",
            salud.cola_frames.load(Relaxed) as f32 / 48.0,
            salud.deriva_ppm.load(Relaxed),
            voz_antes.0,
            voz_antes.1,
        ),
    );

    // 3. Retraso: el mismo sonido de ambiente en el micrófono directo y tras el cable.
    match (directo.desde(t_medida, HZ), del_cable.desde(t_medida, HZ + HZ / 2)) {
        (Some(d), Some(c)) => {
            let (ms, parecido) = retraso(d, c);
            if parecido < 0.5 {
                println!("[ ??  ] retraso: no medible (parecido {parecido:.2}); repite hablando");
            } else {
                informe(
                    ms <= 150.0,
                    format!("retraso micrófono -> CABLE Output: {ms:.0} ms (parecido {parecido:.2})"),
                );
            }
        }
        _ => informe(false, "retraso: falta audio grabado".into()),
    }

    // 4. La captura del PC no contiene el tono propio.
    let captura = mono(&captura);
    let maximo = |hz| {
        captura.chunks_exact(HZ / 10).map(|c| amplitud(c, hz)).fold(0.0, f32::max)
    };
    let (propio, ajeno) = (maximo(PROPIO), maximo(AJENO));
    informe(propio < VOLUMEN * 0.1, format!("captura sin nuestros sonidos (nivel {propio:.4})"));
    if ajeno > VOLUMEN * 0.5 {
        informe(true, format!("captura con el tono de otro programa (nivel {ajeno:.4})"));
    } else {
        println!("[ ??  ] captura de otros programas: no sonaba `fase0 tono` (nivel {ajeno:.4})");
    }
    if fallos > 0 { Err(format!("{fallos} comprobaciones fallaron").into()) } else { Ok(()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn detecta_el_tono_correcto() {
        let t = mono(&tono(PROPIO, 1));
        assert!((amplitud(&t[..480], PROPIO) - VOLUMEN).abs() < 0.01);
        assert!(amplitud(&t[..4800], AJENO) < 0.01);
    }

    #[test]
    fn mide_el_retraso() {
        // Ruido determinista.
        let mut x = 1u32;
        let ruido: Vec<f32> = (0..9_600)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                x as f32 / u32::MAX as f32 - 0.5
            })
            .collect();
        let mut cable = vec![0.0; 2_400];
        cable.extend(&ruido);
        let (ms, parecido) = retraso(&ruido[..4_800], &cable);
        assert_eq!(ms, 50.0);
        assert!(parecido > 0.99);
    }
}
