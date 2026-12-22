//! Dispositivos, captura y salida. Todo a 48 kHz, estéreo, f32 intercalado.

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::Relaxed};

use rtrb::{Consumer, Producer};
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::audioadapter_buffers::owned::InterleavedOwned;
use rubato::{Adjustable, Fft, FixedAsync, FixedSync, Resampler, Slip};
use wasapi::{
    AudioClient, Device, DeviceEnumerator, Direction, Handle, SampleType, StreamMode, WaveFormat,
    initialize_mta,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
use windows::core::w;

pub type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub const HZ: usize = 48_000;
/// Frames por bloque de mezcla (5 ms).
const BLOQUE: usize = 240;
/// Frames de micrófono que se intentan mantener en cola (20 ms).
const OBJETIVO: usize = 960;
/// A partir de aquí se descarta lo más antiguo (60 ms).
const MAXIMO: usize = 2_880;
/// Frames que caben en la cola del micrófono.
const CAPACIDAD: usize = 9_600;

// ---------- Dispositivos ----------

pub struct Dispositivo {
    pub id: String,
    pub nombre: String,
}

impl Dispositivo {
    fn de(d: &Device) -> Res<Self> {
        Ok(Self { id: d.get_id()?, nombre: d.get_friendlyname()? })
    }

    /// Se mira el adaptador entre paréntesis: el extremo puede llamarse "CABLE Input" o "Altavoces".
    pub fn es_cable(&self) -> bool {
        self.nombre.contains("VB-Audio")
    }
}

pub fn listar(dir: Direction) -> Res<Vec<Dispositivo>> {
    let coleccion = DeviceEnumerator::new()?.get_device_collection(dir)?;
    coleccion.into_iter().map(|d| Dispositivo::de(&d?)).collect()
}

pub fn predeterminado(dir: Direction) -> Res<Dispositivo> {
    Dispositivo::de(&DeviceEnumerator::new()?.get_default_device(dir)?)
}

pub fn cable(dir: Direction) -> Res<Dispositivo> {
    listar(dir)?
        .into_iter()
        .find(|d| d.es_cable() && !d.nombre.contains("16"))
        .ok_or_else(|| "No encuentro VB-CABLE. Instálalo y reinicia.".into())
}

/// Micrófono o auriculares reales: el predeterminado, salvo que sea el propio cable.
pub fn real(dir: Direction, filtro: Option<&str>) -> Res<Dispositivo> {
    let sirve = |d: &Dispositivo| {
        !d.es_cable()
            && filtro.is_none_or(|f| d.nombre.to_lowercase().contains(&f.to_lowercase()))
    };
    if let Ok(d) = predeterminado(dir)
        && sirve(&d)
    {
        return Ok(d);
    }
    listar(dir)?
        .into_iter()
        .find(sirve)
        .ok_or_else(|| "No encuentro un dispositivo real que coincida.".into())
}

// ---------- Utilidades ----------

fn formato() -> WaveFormat {
    WaveFormat::new(32, 32, SampleType::Float, HZ, 2, None)
}

fn a_bytes(m: &[f32]) -> &[u8] {
    // SAFETY: f32 no tiene relleno y u8 no exige alineación.
    unsafe { std::slice::from_raw_parts(m.as_ptr().cast(), size_of_val(m)) }
}

fn a_bytes_mut(m: &mut [f32]) -> &mut [u8] {
    // SAFETY: como arriba; cualquier patrón de bits es un f32 válido.
    unsafe { std::slice::from_raw_parts_mut(m.as_mut_ptr().cast(), size_of_val(m)) }
}

/// Reloj de Windows en unidades de 100 ns, el mismo que usan las marcas de WASAPI.
pub fn ahora() -> u64 {
    let (mut t, mut f) = (0i64, 1i64);
    unsafe {
        let _ = QueryPerformanceCounter(&mut t);
        let _ = QueryPerformanceFrequency(&mut f);
    }
    (t as i128 * 10_000_000 / f as i128) as u64
}

fn prioridad_audio() {
    let mut indice = 0;
    if let Err(e) = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut indice) } {
        eprintln!("aviso: sin prioridad de audio: {e}");
    }
}

pub fn cargar_wav(ruta: &str) -> Res<Vec<f32>> {
    let mut wav = hound::WavReader::open(ruta).map_err(|e| format!("{ruta}: {e}"))?;
    let spec = wav.spec();
    let crudo: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => wav.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let escala = 1.0 / (1i64 << (spec.bits_per_sample - 1)) as f32;
            wav.samples::<i32>().map(|m| m.map(|m| m as f32 * escala)).collect::<Result<_, _>>()?
        }
    };
    let canales = spec.channels as usize;
    let estereo: Vec<f32> = crudo
        .chunks_exact(canales)
        .flat_map(|f| [f[0], if canales > 1 { f[1] } else { f[0] }])
        .collect();
    if estereo.is_empty() || spec.sample_rate as usize == HZ {
        return Ok(estereo);
    }
    let frames = estereo.len() / 2;
    let mut fft = Fft::<f32>::new(spec.sample_rate as usize, HZ, 1024, 2, FixedSync::Both)?;
    let mut salida =
        InterleavedOwned::<f32>::new(0.0, 2, fft.process_all_needed_output_len(frames));
    let entrada = InterleavedSlice::new(&estereo[..], 2, frames)?;
    let (_, hechos) = fft.process_all_into_buffer(&entrada, &mut salida, frames, None)?;
    let mut datos = salida.take_data();
    datos.truncate(hechos * 2);
    Ok(datos)
}

// ---------- Captura ----------

fn iniciar(mut cliente: AudioClient, dir: Direction) -> Res<(AudioClient, Handle)> {
    let modo = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
    cliente.initialize_client(&formato(), dir, modo, None)?;
    let evento = cliente.set_get_eventhandle()?;
    Ok((cliente, evento))
}

pub fn cliente_de(id: &str) -> Res<AudioClient> {
    Ok(DeviceEnumerator::new()?.get_device(id)?.get_iaudioclient()?)
}

/// Todo lo que suena en el PC menos este programa.
pub fn cliente_loopback() -> Res<AudioClient> {
    // `false` = modo EXCLUSIÓN del proceso indicado, aunque la documentación diga otra cosa.
    Ok(AudioClient::new_application_loopback_client(std::process::id(), false)?)
}

/// Llama a `recibir(muestras, marca_de_tiempo)` por cada paquete, hasta que `salir` sea cierto.
pub fn capturar(
    abrir: impl FnOnce() -> Res<AudioClient>,
    salir: &AtomicBool,
    mut recibir: impl FnMut(&[f32], u64),
) -> Res<()> {
    initialize_mta().ok()?;
    prioridad_audio();
    let (cliente, evento) = iniciar(abrir()?, Direction::Capture)?;
    let lector = cliente.get_audiocaptureclient()?;
    // Un segundo: en loopback por proceso Windows no informa el tamaño real.
    let mut buf = vec![0f32; HZ * 2];
    cliente.start_stream()?;
    while !salir.load(Relaxed) {
        // En loopback es normal que no llegue nada si no suena nada.
        let _ = evento.wait_for_event(200);
        while lector.get_next_packet_size()?.unwrap_or(0) > 0 {
            let (frames, info) = lector.read_from_device(a_bytes_mut(&mut buf))?;
            recibir(&buf[..frames as usize * 2], info.timestamp);
        }
    }
    cliente.stop_stream()?;
    Ok(())
}

// ---------- Salida ----------

/// Órdenes para los hilos de audio.
#[derive(Default)]
pub struct Control {
    pub disparo: AtomicU32,
    pub corte: AtomicU32,
    pub salir: AtomicBool,
}

/// Salud de la unión micrófono -> cable.
#[derive(Default)]
pub struct Salud {
    /// Veces que la cola se quedó vacía: cada una es un corte en la voz.
    pub cortes: AtomicU32,
    /// Veces que hubo que descartar voz por retraso.
    pub descartes: AtomicU32,
    pub cola_frames: AtomicU32,
    pub deriva_ppm: AtomicI32,
}

/// Envía el micrófono a la cola. Si no cabe, descarta frames completos.
pub fn encolar(cola: &mut Producer<f32>, muestras: &[f32], salud: &Salud) {
    let n = muestras.len().min(cola.slots() & !1);
    if n < muestras.len() {
        salud.descartes.fetch_add(1, Relaxed);
    }
    let _ = cola.push_entire_slice(&muestras[..n]);
}

/// Lee el micrófono de la cola corrigiendo la diferencia entre relojes.
pub struct Microfono {
    cola: Consumer<f32>,
    salud: Arc<Salud>,
    slip: Slip<f32>,
    entrada: Vec<f32>,
    media: f64,
    llenando: bool,
}

impl Microfono {
    pub fn new(cola: Consumer<f32>, salud: Arc<Salud>) -> Res<Self> {
        let slip = Slip::new(BLOQUE, 2, FixedAsync::Output)?;
        let entrada = vec![0.0; slip.input_frames_max() * 2];
        Ok(Self { cola, salud, slip, entrada, media: OBJETIVO as f64, llenando: true })
    }

    /// Rellena un bloque de `BLOQUE` frames.
    fn leer(&mut self, bloque: &mut [f32]) -> Res<()> {
        bloque.fill(0.0);
        let mut hay = self.cola.slots() / 2;
        if self.llenando {
            if hay < OBJETIVO {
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
            return Ok(());
        }
        self.cola.pop_entire_slice(&mut self.entrada[..n * 2])?;
        let entrada = InterleavedSlice::new(&self.entrada[..], 2, n)?;
        let mut salida = InterleavedSlice::new_mut(bloque, 2, BLOQUE)?;
        self.slip.process_into_buffer(&entrada, &mut salida, None)?;

        // Cola más llena de lo previsto -> relación menor que 1 -> se consume más.
        self.media += (hay as f64 - self.media) * 0.01;
        let relacion = (1.0 - (self.media - OBJETIVO as f64) * 3e-6).clamp(0.998, 1.002);
        self.slip.set_resample_ratio(relacion, false)?;
        self.salud.cola_frames.store(self.media as u32, Relaxed);
        self.salud.deriva_ppm.store(((relacion - 1.0) * 1e6) as i32, Relaxed);
        Ok(())
    }
}

/// Suma el sonido desde `pos` y deja el resultado dentro de rango.
/// shortcut: recorta en seco al saturar; el limitador de verdad llega con el motor (fase 1).
fn sumar_sonido(bloque: &mut [f32], sonido: &[f32], pos: &mut usize, volumen: f32) {
    let resto = &sonido[(*pos).min(sonido.len())..];
    for (b, s) in bloque.iter_mut().zip(resto) {
        *b += s * volumen;
    }
    *pos += bloque.len().min(resto.len());
    for b in bloque {
        *b = b.clamp(-0.98, 0.98);
    }
}

/// Reproduce en `id` el sonido (cada vez que se dispara) sumado al micrófono, si lo hay.
pub fn reproducir(
    id: &str,
    sonido: &[f32],
    volumen: f32,
    mut mic: Option<Microfono>,
    control: &Control,
) -> Res<()> {
    initialize_mta().ok()?;
    prioridad_audio();
    let (cliente, evento) = iniciar(cliente_de(id)?, Direction::Render)?;
    let escritor = cliente.get_audiorenderclient()?;
    let mut bloque = [0f32; BLOQUE * 2];
    let mut pos = sonido.len();
    let mut disparo = control.disparo.load(Relaxed);
    let mut corte = control.corte.load(Relaxed);
    cliente.start_stream()?;
    while !control.salir.load(Relaxed) {
        evento.wait_for_event(2_000)?;
        while cliente.get_available_space_in_frames()? as usize >= BLOQUE {
            match &mut mic {
                Some(m) => m.leer(&mut bloque)?,
                None => bloque.fill(0.0),
            }
            let c = control.corte.load(Relaxed);
            if c != corte {
                corte = c;
                pos = sonido.len();
            }
            let d = control.disparo.load(Relaxed);
            if d != disparo {
                disparo = d;
                pos = 0;
            }
            sumar_sonido(&mut bloque, sonido, &mut pos, volumen);
            escritor.write_to_device(a_bytes(&bloque), None)?;
        }
    }
    cliente.stop_stream()?;
    Ok(())
}

pub fn cola_microfono() -> (Producer<f32>, Consumer<f32>) {
    rtrb::RingBuffer::new(CAPACIDAD * 2)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_suma_no_satura_y_termina() {
        let sonido = vec![0.9; 6];
        let mut pos = 0;
        let mut bloque = [0.5f32; 4];
        sumar_sonido(&mut bloque, &sonido, &mut pos, 1.0);
        assert_eq!(bloque, [0.98; 4]);
        let mut bloque = [0.0f32; 4];
        sumar_sonido(&mut bloque, &sonido, &mut pos, 0.5);
        assert_eq!(bloque, [0.45, 0.45, 0.0, 0.0]);
        assert_eq!(pos, 6);
    }

    /// Una hora virtual con relojes distintos: ni cortes ni descartes tras el arranque.
    #[test]
    fn la_deriva_se_corrige() {
        for ppm in [-200.0, 200.0] {
            let salud = Arc::new(Salud::default());
            let (mut tx, rx) = cola_microfono();
            let mut mic = Microfono::new(rx, salud.clone()).unwrap();
            let paquete = [0.1f32; 480 * 2];
            let mut bloque = [0f32; BLOQUE * 2];
            let mut pendiente = 0.0;
            for _ in 0..(3600 * HZ / BLOQUE) {
                pendiente += BLOQUE as f64 * (1.0 + ppm / 1e6);
                while pendiente >= 480.0 {
                    encolar(&mut tx, &paquete, &salud);
                    pendiente -= 480.0;
                }
                mic.leer(&mut bloque).unwrap();
            }
            assert_eq!(salud.cortes.load(Relaxed), 0, "{ppm} ppm");
            assert_eq!(salud.descartes.load(Relaxed), 0, "{ppm} ppm");
        }
    }
}
