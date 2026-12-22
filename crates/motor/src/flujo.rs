//! Flujos de WASAPI que se rehacen solos cuando un dispositivo falla, desaparece o vuelve.

use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{JoinHandle, sleep};
use std::time::{Duration, Instant};

use wasapi::{
    AudioClient, DeviceEnumerator, DeviceEventCallbacks, Direction, Handle, SampleType, StreamMode,
    WaveFormat, initialize_mta,
};
use windows::Win32::System::Threading::AvSetMmThreadCharacteristicsW;
use windows::core::w;

use crate::dispositivos::Dispositivo;
use crate::{BLOQUE, Bloque, HZ, Res};

// ---------- Flujo supervisado ----------

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(u8)]
pub(crate) enum Fase {
    SinDispositivo,
    Activo,
    Error,
}

/// Qué dispositivo debe usar un hilo de audio, y cómo le va.
pub(crate) struct Flujo {
    dispositivo: Mutex<Option<Dispositivo>>,
    /// Cambia cuando hay que reabrir; el hilo de audio la mira sin bloquearse.
    version: AtomicU32,
    salir: AtomicBool,
    fase: AtomicU8,
    pub error: Mutex<Option<String>>,
}

impl Flujo {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            dispositivo: Mutex::new(None),
            version: AtomicU32::new(0),
            salir: AtomicBool::new(false),
            fase: AtomicU8::new(Fase::SinDispositivo as u8),
            error: Mutex::new(None),
        })
    }

    pub fn fase(&self) -> Fase {
        match self.fase.load(Relaxed) {
            x if x == Fase::Activo as u8 => Fase::Activo,
            x if x == Fase::Error as u8 => Fase::Error,
            _ => Fase::SinDispositivo,
        }
    }

    /// Solo reabre si el dispositivo cambió: los demás flujos no deben notar nada.
    pub fn apuntar(&self, nuevo: Option<Dispositivo>) {
        let mut actual = self.dispositivo.lock().unwrap();
        if actual.as_ref().map(|d| &d.id) != nuevo.as_ref().map(|d| &d.id) {
            *actual = nuevo;
            self.version.fetch_add(1, Relaxed);
        }
    }

    pub fn reabrir(&self) {
        self.version.fetch_add(1, Relaxed);
    }

    pub fn dispositivo(&self) -> Option<Dispositivo> {
        self.dispositivo.lock().unwrap().clone()
    }

    pub fn terminar(&self) {
        self.salir.store(true, Relaxed);
    }

    fn sigue(&self, version: u32) -> bool {
        !self.salir.load(Relaxed) && self.version.load(Relaxed) == version
    }

    /// Mantiene abierto el flujo hasta `terminar`. `parado` se llama a menudo mientras no hay audio.
    pub fn supervisar(
        &self,
        mut correr: impl FnMut(&str, &dyn Fn() -> bool) -> Res<()>,
        mut parado: impl FnMut(),
    ) {
        let _ = initialize_mta();
        prioridad_audio();
        const ESPERAS_MS: [u64; 5] = [250, 500, 1_000, 2_000, 5_000];
        let mut fallos = 0;
        let mut version_anterior = None;
        while !self.salir.load(Relaxed) {
            let version = self.version.load(Relaxed);
            if version_anterior != Some(version) {
                fallos = 0;
                version_anterior = Some(version);
            }
            let espera = match self.dispositivo() {
                None => {
                    self.fase.store(Fase::SinDispositivo as u8, Relaxed);
                    Duration::MAX
                }
                Some(d) => {
                    let inicio = Instant::now();
                    match correr(&d.id, &|| self.sigue(version)) {
                        Ok(()) => continue,
                        Err(e) => {
                            self.fase.store(Fase::Error as u8, Relaxed);
                            *self.error.lock().unwrap() = Some(e.to_string());
                            if inicio.elapsed() > Duration::from_secs(5) {
                                fallos = 0;
                            }
                            let ms = ESPERAS_MS[fallos.min(ESPERAS_MS.len() - 1)];
                            fallos += 1;
                            Duration::from_millis(ms)
                        }
                    }
                }
            };
            let desde = Instant::now();
            while self.sigue(version) && desde.elapsed() < espera {
                parado();
                sleep(Duration::from_millis(50));
            }
        }
    }

    fn activo(&self) {
        *self.error.lock().unwrap() = None;
        self.fase.store(Fase::Activo as u8, Relaxed);
    }

    /// Llama a `recibir` con cada paquete de audio.
    pub fn capturar(
        &self,
        id: &str,
        sigue: &dyn Fn() -> bool,
        recibir: &mut dyn FnMut(&[f32]),
    ) -> Res<()> {
        self.leer(cliente_de(id)?, false, sigue, &mut |m, _| recibir(m), &mut || {})
    }

    /// Todo lo que suena en el PC menos esta app, con su marca de tiempo. `pulso` se llama a
    /// menudo aunque no suene nada.
    pub fn capturar_pc(
        &self,
        sigue: &dyn Fn() -> bool,
        recibir: &mut dyn FnMut(&[f32], u64),
        pulso: &mut dyn FnMut(),
    ) -> Res<()> {
        // `false` = modo EXCLUSIÓN del proceso indicado, aunque la documentación diga otra cosa.
        let cliente = AudioClient::new_application_loopback_client(std::process::id(), false)?;
        self.leer(cliente, true, sigue, recibir, pulso)
    }

    fn leer(
        &self,
        cliente: AudioClient,
        puede_callar: bool,
        sigue: &dyn Fn() -> bool,
        recibir: &mut dyn FnMut(&[f32], u64),
        pulso: &mut dyn FnMut(),
    ) -> Res<()> {
        let (cliente, evento) = iniciar(cliente, Direction::Capture)?;
        let lector = cliente.get_audiocaptureclient()?;
        // Un segundo: al capturar el PC, Windows no informa el tamaño real.
        let mut buf = vec![0f32; HZ * 2];
        cliente.start_stream()?;
        self.activo();
        while sigue() {
            if puede_callar {
                let _ = evento.wait_for_event(100);
            } else {
                evento.wait_for_event(2_000)?;
            }
            while lector.get_next_packet_size()?.unwrap_or(0) > 0 {
                let (frames, info) = lector.read_from_device(a_bytes_mut(&mut buf))?;
                recibir(&buf[..frames as usize * 2], info.timestamp);
            }
            pulso();
        }
        cliente.stop_stream()?;
        Ok(())
    }

    /// Pide a `rellenar` cada bloque que el dispositivo necesita.
    pub fn reproducir(
        &self,
        id: &str,
        sigue: &dyn Fn() -> bool,
        rellenar: &mut dyn FnMut(&mut Bloque) -> Res<()>,
    ) -> Res<()> {
        let (cliente, evento) = iniciar(cliente_de(id)?, Direction::Render)?;
        let escritor = cliente.get_audiorenderclient()?;
        let mut bloque: Bloque = [0.0; BLOQUE * 2];
        cliente.start_stream()?;
        self.activo();
        while sigue() {
            evento.wait_for_event(2_000)?;
            while cliente.get_available_space_in_frames()? as usize >= BLOQUE {
                rellenar(&mut bloque)?;
                escritor.write_to_device(a_bytes(&bloque), None)?;
            }
        }
        cliente.stop_stream()?;
        Ok(())
    }
}

fn cliente_de(id: &str) -> Res<AudioClient> {
    Ok(DeviceEnumerator::new()?.get_device(id)?.get_iaudioclient()?)
}

fn iniciar(mut cliente: AudioClient, dir: Direction) -> Res<(AudioClient, Handle)> {
    let formato = WaveFormat::new(32, 32, SampleType::Float, HZ, 2, None);
    let modo = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };
    cliente.initialize_client(&formato, dir, modo, None)?;
    let evento = cliente.set_get_eventhandle()?;
    Ok((cliente, evento))
}

fn prioridad_audio() {
    let mut indice = 0;
    // Sin prioridad la app funciona igual, solo que aguanta peor un PC saturado.
    let _ = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut indice) };
}

fn a_bytes(m: &[f32]) -> &[u8] {
    // SAFETY: f32 no tiene relleno y u8 no exige alineación.
    unsafe { std::slice::from_raw_parts(m.as_ptr().cast(), size_of_val(m)) }
}

fn a_bytes_mut(m: &mut [f32]) -> &mut [u8] {
    // SAFETY: como arriba; cualquier patrón de bits es un f32 válido.
    unsafe { std::slice::from_raw_parts_mut(m.as_mut_ptr().cast(), size_of_val(m)) }
}

// ---------- Vigilante ----------

pub(crate) type Preferencia = Arc<Mutex<Option<String>>>;
type Elegir = Box<dyn Fn() -> Option<Dispositivo> + Send>;

enum Aviso {
    Revisar,
    Salir,
}

/// Escucha los cambios de dispositivos de Windows y reapunta los flujos.
pub(crate) struct Vigilante {
    avisos: Sender<Aviso>,
    hilo: Option<JoinHandle<()>>,
}

impl Vigilante {
    pub fn new(flujos: Vec<(Arc<Flujo>, Elegir)>) -> Res<Self> {
        let (avisos, rx) = channel();
        let tx = avisos.clone();
        let hilo = std::thread::Builder::new()
            .name("vigilante".into())
            .spawn(move || vigilar(&flujos, tx, rx))?;
        Ok(Self { avisos, hilo: Some(hilo) })
    }

    pub fn revisar(&self) {
        let _ = self.avisos.send(Aviso::Revisar);
    }
}

impl Drop for Vigilante {
    fn drop(&mut self) {
        let _ = self.avisos.send(Aviso::Salir);
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

fn vigilar(flujos: &[(Arc<Flujo>, Elegir)], tx: Sender<Aviso>, rx: Receiver<Aviso>) {
    let _ = initialize_mta();
    // Los avisos llegan en hilos de Windows: aquí solo se pide revisar.
    let mut avisos = DeviceEventCallbacks::new();
    let t = tx.clone();
    avisos.set_device_state_callback(move |_, _| drop(t.send(Aviso::Revisar)));
    let t = tx.clone();
    avisos.set_device_added_callback(move |_| drop(t.send(Aviso::Revisar)));
    let t = tx.clone();
    avisos.set_device_removed_callback(move |_| drop(t.send(Aviso::Revisar)));
    avisos.set_default_device_callback(move |_, _, _| drop(tx.send(Aviso::Revisar)));
    let _registro =
        DeviceEnumerator::new().and_then(|e| e.register_notification_callback(avisos));

    loop {
        for (flujo, elegir) in flujos {
            flujo.apuntar(elegir());
        }
        // Un solo cambio genera varios avisos seguidos: se esperan juntos.
        match rx.recv() {
            Ok(Aviso::Revisar) => sleep(Duration::from_millis(100)),
            _ => return,
        }
        while let Ok(aviso) = rx.try_recv() {
            if matches!(aviso, Aviso::Salir) {
                return;
            }
        }
    }
}

/// Hilo de audio con nombre, para reconocerlo en un depurador.
pub(crate) fn hilo(nombre: &str, f: impl FnOnce() + Send + 'static) -> Res<JoinHandle<()>> {
    Ok(std::thread::Builder::new().name(nombre.into()).spawn(f)?)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn d(id: &str) -> Option<Dispositivo> {
        Some(Dispositivo { id: id.into(), nombre: id.into() })
    }

    fn esperar(mut listo: impl FnMut() -> bool) {
        let inicio = Instant::now();
        while !listo() {
            assert!(inicio.elapsed() < Duration::from_secs(3), "no llegó a tiempo");
            sleep(Duration::from_millis(5));
        }
    }

    /// Desenchufar y enchufar, sin dispositivos: el flujo falla, espera y vuelve en menos de 3 s.
    #[test]
    fn se_recupera_de_un_dispositivo_que_falla() {
        let flujo = Flujo::new();
        let roto = Arc::new(AtomicBool::new(false));
        let descartes = Arc::new(AtomicU32::new(0));
        let (f, r, c) = (flujo.clone(), roto.clone(), descartes.clone());
        let h = hilo("prueba", move || {
            f.supervisar(
                |_, sigue| {
                    while sigue() {
                        if r.load(Relaxed) {
                            return Err("desconectado".into());
                        }
                        f.activo();
                        sleep(Duration::from_millis(1));
                    }
                    Ok(())
                },
                || {
                    c.fetch_add(1, Relaxed);
                },
            )
        })
        .unwrap();

        assert_eq!(flujo.fase(), Fase::SinDispositivo);
        flujo.apuntar(d("usb"));
        esperar(|| flujo.fase() == Fase::Activo);
        roto.store(true, Relaxed);
        esperar(|| flujo.fase() == Fase::Error);
        assert_eq!(flujo.error.lock().unwrap().as_deref(), Some("desconectado"));
        flujo.apuntar(None);
        esperar(|| flujo.fase() == Fase::SinDispositivo);
        assert!(descartes.load(Relaxed) > 0);
        roto.store(false, Relaxed);
        flujo.apuntar(d("usb"));
        esperar(|| flujo.fase() == Fase::Activo);
        flujo.terminar();
        h.join().unwrap();
    }

    #[test]
    fn apuntar_al_mismo_dispositivo_no_reabre() {
        let flujo = Flujo::new();
        flujo.apuntar(d("usb"));
        let v = flujo.version.load(Relaxed);
        flujo.apuntar(d("usb"));
        assert_eq!(flujo.version.load(Relaxed), v);
        flujo.apuntar(d("otro"));
        assert_ne!(flujo.version.load(Relaxed), v);
    }
}
