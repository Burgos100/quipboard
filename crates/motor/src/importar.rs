//! De un archivo cualquiera a 48 kHz, estéreo, 16 bits, con su ganancia de volumen parejo.

use std::fs::File;
use std::path::Path;

use ebur128::{EbuR128, Mode};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::audioadapter_buffers::owned::InterleavedOwned;
use rubato::{Fft, FixedSync, Resampler};
use symphonia::core::errors::Error as ErrorAudio;
use symphonia::core::formats::TrackType;
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;

use crate::{HZ, Res};

const MAX_MINUTOS: usize = 5;
/// Sonoridad a la que se llevan todos los sonidos, en LUFS.
const SONORIDAD: f64 = -16.0;
/// Subir más solo inflaría el ruido.
const SUBIDA_MAXIMA_DB: f64 = 12.0;

pub struct Importado {
    pub muestras: Vec<i16>,
    pub ganancia_db: f32,
}

pub fn db_a_lineal(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn importar(ruta: &Path) -> Res<Importado> {
    let (estereo, hz) = decodificar(ruta)?;
    preparar(&remuestrear(estereo, hz)?)
}

/// De audio ya a 48 kHz y estéreo a lo que se guarda.
pub(crate) fn preparar(estereo: &[f32]) -> Res<Importado> {
    let ganancia_db = ganancia(estereo)? as f32;
    let muestras =
        estereo.iter().map(|m| (m * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16).collect();
    Ok(Importado { muestras, ganancia_db })
}

fn decodificar(ruta: &Path) -> Res<(Vec<f32>, usize)> {
    let archivo = File::open(ruta).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
    let flujo = MediaSourceStream::new(Box::new(archivo), Default::default());
    let mut pista_por_extension = Hint::new();
    if let Some(ext) = ruta.extension().and_then(|e| e.to_str()) {
        pista_por_extension.with_extension(ext);
    }
    let mut formato = symphonia::default::get_probe()
        .probe(&pista_por_extension, flujo, Default::default(), Default::default())
        .map_err(|_| "No es un archivo de audio compatible (WAV, MP3, FLAC, OGG o M4A).")?;
    let pista = formato.default_track(TrackType::Audio).ok_or("El archivo no tiene audio.")?;
    let id = pista.id;
    let parametros = pista
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("No se reconoce el audio del archivo.")?;
    let mut decodificador = symphonia::default::get_codecs()
        .make_audio_decoder(parametros, &Default::default())
        .map_err(|_| "Este tipo de audio aún no es compatible.")?;

    let mut estereo: Vec<f32> = Vec::new();
    let mut paquete: Vec<f32> = Vec::new();
    let mut hz = 0;
    // Un archivo cortado a la mitad conserva lo que se pudo leer.
    while let Ok(Some(p)) = formato.next_packet() {
        if p.track_id != id {
            continue;
        }
        let audio = match decodificador.decode(&p) {
            Ok(audio) => audio,
            Err(ErrorAudio::DecodeError(_)) => continue,
            Err(_) => break,
        };
        let canales = audio.num_planes();
        let hz_paquete = audio.spec().rate() as usize;
        if canales == 0 || hz_paquete == 0 || (hz != 0 && hz != hz_paquete) {
            return Err("El audio del archivo está dañado.".into());
        }
        hz = hz_paquete;
        audio.copy_to_vec_interleaved(&mut paquete);
        // shortcut: de un archivo multicanal se usan los dos primeros canales; mezclar los demás
        // cuando alguien importe audio 5.1.
        estereo.extend(
            paquete.chunks_exact(canales).flat_map(|f| [f[0], f[(canales > 1) as usize]]),
        );
        if estereo.len() / 2 > MAX_MINUTOS * 60 * hz {
            return Err(format!("Dura más de {MAX_MINUTOS} minutos.").into());
        }
    }
    if estereo.is_empty() {
        return Err("El archivo está dañado o no contiene sonido.".into());
    }
    Ok((estereo, hz))
}

fn remuestrear(estereo: Vec<f32>, hz: usize) -> Res<Vec<f32>> {
    if hz == HZ {
        return Ok(estereo);
    }
    let frames = estereo.len() / 2;
    let mut fft = Fft::<f32>::new(hz, HZ, 1024, 2, FixedSync::Both)?;
    let mut salida =
        InterleavedOwned::<f32>::new(0.0, 2, fft.process_all_needed_output_len(frames));
    let entrada = InterleavedSlice::new(&estereo[..], 2, frames)?;
    let (_, hechos) = fft.process_all_into_buffer(&entrada, &mut salida, frames, None)?;
    let mut datos = salida.take_data();
    datos.truncate(hechos * 2);
    Ok(datos)
}

/// Decibelios que hay que sumar para llegar a `SONORIDAD`.
fn ganancia(estereo: &[f32]) -> Res<f64> {
    let frames = estereo.len() / 2;
    let sonoridad = if frames >= HZ * 2 / 5 {
        let mut medidor = EbuR128::new(2, HZ as u32, Mode::I)?;
        medidor.add_frames_f32(estereo)?;
        medidor.loudness_global()?
    } else {
        // Menos de 400 ms no llenan un bloque de medida: se usa la potencia media.
        let suma: f64 = estereo.iter().map(|m| (*m as f64).powi(2)).sum();
        -0.691 + 10.0 * (suma / frames.max(1) as f64).log10()
    };
    // El silencio mide menos infinito y se deja como está.
    Ok(if sonoridad.is_finite() { (SONORIDAD - sonoridad).min(SUBIDA_MAXIMA_DB) } else { 0.0 })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn seno(nivel: f32, frames: usize) -> Vec<f32> {
        (0..frames)
            .flat_map(|i| [(i as f32 * std::f32::consts::TAU / 48.0).sin() * nivel; 2])
            .collect()
    }

    #[test]
    fn fuertes_y_suaves_quedan_parejos() {
        for nivel in [0.06, 0.2, 1.0] {
            let mut s = seno(nivel, HZ);
            let g = db_a_lineal(ganancia(&s).unwrap() as f32);
            s.iter_mut().for_each(|m| *m *= g);
            assert!(ganancia(&s).unwrap().abs() < 1.0, "nivel {nivel}");
        }
    }

    #[test]
    fn casos_limite_de_volumen() {
        // 100 ms: se mide por potencia y queda cerca de lo que daría un clip largo.
        let corto = ganancia(&seno(0.2, HZ / 10)).unwrap();
        let largo = ganancia(&seno(0.2, HZ)).unwrap();
        assert!((corto - largo).abs() < 1.5, "{corto} y {largo}");
        assert_eq!(ganancia(&seno(0.001, HZ)).unwrap(), SUBIDA_MAXIMA_DB);
        assert_eq!(ganancia(&vec![0.0; HZ * 2]).unwrap(), 0.0);
        assert_eq!(ganancia(&[0.0; 200]).unwrap(), 0.0);
    }
}
