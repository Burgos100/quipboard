//! De un archivo cualquiera a 48 kHz, estéreo, 16 bits, con su ganancia de volumen parejo.

use std::fs::File;
use std::io::Cursor;
use std::path::Path;

use ebur128::{EbuR128, Mode};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::audioadapter_buffers::owned::InterleavedOwned;
use rubato::{Fft, FixedSync, Resampler};
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::errors::Error as ErrorAudio;
use symphonia::core::formats::{FormatReader, TrackType};
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::{MediaSource, MediaSourceStream};
use unsafe_libopus::{OpusDecoder, opus_decode_float, opus_decoder_create, opus_decoder_destroy};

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
    let archivo = File::open(ruta).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
    let extension = ruta.extension().and_then(|e| e.to_str());
    let (estereo, hz) = decodificar(Box::new(archivo), extension)?;
    preparar(&remuestrear(estereo, hz)?)
}

/// Un audio que ya está en memoria, sin nombre ni extensión.
pub fn importar_datos(datos: Vec<u8>) -> Res<Importado> {
    let (estereo, hz) = decodificar(Box::new(Cursor::new(datos)), None)?;
    preparar(&remuestrear(estereo, hz)?)
}

/// De audio ya a 48 kHz y estéreo a lo que se guarda.
pub(crate) fn preparar(estereo: &[f32]) -> Res<Importado> {
    let ganancia_db = ganancia(estereo)? as f32;
    let muestras =
        estereo.iter().map(|m| (m * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16).collect();
    Ok(Importado { muestras, ganancia_db })
}

fn decodificar(origen: Box<dyn MediaSource>, extension: Option<&str>) -> Res<(Vec<f32>, usize)> {
    let flujo = MediaSourceStream::new(origen, Default::default());
    let mut pista_por_extension = Hint::new();
    if let Some(ext) = extension {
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
    if parametros.codec == CODEC_ID_OPUS {
        if parametros.channels.as_ref().is_some_and(|c| c.count() > 2) {
            return Err("El audio Opus de más de dos canales aún no es compatible.".into());
        }
        let sobra = pista.delay.unwrap_or(0) as usize;
        return Ok((decodificar_opus(&mut *formato, id, sobra)?, HZ));
    }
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

/// Symphonia lee el contenedor, pero no trae decodificador de Opus.
fn decodificar_opus(formato: &mut dyn FormatReader, id: u32, sobra: usize) -> Res<Vec<f32>> {
    /// Lo más que dura un paquete: 120 ms.
    const PAQUETE: usize = HZ * 120 / 1_000;
    struct Opus(*mut OpusDecoder);
    impl Drop for Opus {
        fn drop(&mut self) {
            // SAFETY: lo creó `opus_decoder_create` y nadie más lo libera.
            unsafe { opus_decoder_destroy(self.0) }
        }
    }
    let mut error = 0;
    // SAFETY: `error` vive durante la llamada. Con dos canales, el mono sale en ambos.
    let opus = Opus(unsafe { opus_decoder_create(HZ as i32, 2, &mut error) });
    if opus.0.is_null() || error != 0 {
        return Err("No se pudo preparar el decodificador de Opus.".into());
    }
    let mut estereo: Vec<f32> = Vec::new();
    let mut paquete = vec![0.0; PAQUETE * 2];
    while let Ok(Some(p)) = formato.next_packet() {
        if p.track_id != id || p.data.is_empty() {
            continue;
        }
        // SAFETY: los tamaños que se pasan son los de `p.data` y `paquete`.
        let frames = unsafe {
            let (datos, largo) = (p.data.as_ptr(), p.data.len() as i32);
            opus_decode_float(&mut *opus.0, datos, largo, paquete.as_mut_ptr(), PAQUETE as i32, 0)
        };
        // Negativo: paquete dañado; se sigue con el próximo.
        estereo.extend(&paquete[..frames.max(0) as usize * 2]);
        if estereo.len() / 2 > MAX_MINUTOS * 60 * HZ {
            return Err(format!("Dura más de {MAX_MINUTOS} minutos.").into());
        }
    }
    // Opus empieza con unos milisegundos de relleno.
    estereo.drain(..(sobra * 2).min(estereo.len()));
    if estereo.is_empty() {
        return Err("El archivo está dañado o no contiene sonido.".into());
    }
    Ok(estereo)
}

pub(crate) fn remuestrear(estereo: Vec<f32>, hz: usize) -> Res<Vec<f32>> {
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

/// La ganancia de volumen parejo de un trozo de un audio ya importado.
pub fn ganancia_de(muestras: &[i16]) -> Res<f32> {
    let estereo: Vec<f32> = muestras.iter().map(|m| f32::from(*m) / 32_768.0).collect();
    Ok(ganancia(&estereo)? as f32)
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
