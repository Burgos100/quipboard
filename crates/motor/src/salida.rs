//! A dónde van los sonidos: a tus auriculares y a los demás.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::dispositivos::{cable, elegir_auriculares, elegir_microfono};
use crate::flujo::{Fase, Flujo, Preferencia, Vigilante, hilo};
use crate::limitador::Limitador;
use crate::mezclador::Mezclador;
use crate::microfono::{Salud, microfono};
use crate::{BLOQUE, Bloque, Res};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EstadoSalida {
    Activa,
    /// Falta el dispositivo de salida (en el cable: VB-CABLE no está).
    SinDispositivo,
    /// Los sonidos salen, pero la voz no.
    SinMicrofono,
    Error,
}

/// Cómo llega el sonido a los demás. Recibe SOLO los sonidos: el micrófono es asunto de cada
/// implementación, para que un APO pueda sustituir al cable sin tocar el resto.
pub trait SalidaAOtros: Send {
    fn abrir(&mut self, sonidos: Mezclador) -> Res<()>;
    fn estado(&self) -> EstadoSalida;
    /// `None` usa el micrófono predeterminado de Windows.
    fn elegir_microfono(&mut self, id: Option<String>);
    /// Quitar el ruido de fondo de la voz.
    fn limpiar_voz(&self, activo: bool);
    /// Pico de la voz desde la última consulta, de 0 a 1.
    fn nivel_microfono(&self) -> f32;
}

/// Hilos de audio y vigilante de una salida; al soltarse, se cierran.
#[derive(Default)]
struct Hilos {
    vigilante: Option<Vigilante>,
    flujos: Vec<(Arc<Flujo>, JoinHandle<()>)>,
}

impl Drop for Hilos {
    fn drop(&mut self) {
        self.vigilante = None;
        self.flujos.iter().for_each(|(f, _)| f.terminar());
        for (_, h) in self.flujos.drain(..) {
            let _ = h.join();
        }
    }
}

/// Hilo que reproduce un mezclador, con `base` poniendo primero lo que vaya debajo.
fn hilo_salida(
    nombre: &str,
    flujo: Arc<Flujo>,
    mut mezclador: Mezclador,
    mut base: impl FnMut(&mut Bloque) -> Res<()> + Send + 'static,
) -> Res<JoinHandle<()>> {
    hilo(nombre, move || {
        // Dos cierres lo usan, nunca a la vez y siempre en este hilo.
        let mezclador = std::cell::RefCell::new(&mut mezclador);
        let mut limitador = Limitador::default();
        flujo.supervisar(
            |id, sigue| {
                let mut mezclador = mezclador.borrow_mut();
                flujo.reproducir(id, sigue, &mut |bloque| {
                    base(bloque)?;
                    mezclador.sumar(bloque);
                    limitador.procesar(bloque);
                    Ok(())
                })
            },
            || mezclador.borrow_mut().descartar(),
        )
    })
}

// ---------- Auriculares ----------

pub struct Monitor {
    preferencia: Preferencia,
    flujo: Arc<Flujo>,
    hilos: Hilos,
}

impl Monitor {
    /// `None` sigue a la salida predeterminada de Windows.
    pub fn new(id: Option<String>) -> Self {
        Self {
            preferencia: Arc::new(Mutex::new(id)),
            flujo: Flujo::new(),
            hilos: Hilos::default(),
        }
    }

    pub(crate) fn abrir(&mut self, sonidos: Mezclador) -> Res<()> {
        let h = hilo_salida("auriculares", self.flujo.clone(), sonidos, |b| {
            b.fill(0.0);
            Ok(())
        })?;
        self.hilos.flujos.push((self.flujo.clone(), h));
        let p = self.preferencia.clone();
        self.hilos.vigilante = Some(Vigilante::new(vec![(
            self.flujo.clone(),
            Box::new(move || elegir_auriculares(p.lock().unwrap().as_deref())),
        )])?);
        Ok(())
    }

    pub fn elegir(&mut self, id: Option<String>) {
        *self.preferencia.lock().unwrap() = id;
        if let Some(v) = &self.hilos.vigilante {
            v.revisar();
        }
    }

    pub fn estado(&self) -> EstadoSalida {
        estado_de(&self.flujo)
    }

    /// Nombre del dispositivo en uso, que puede no ser el elegido si se desconectó.
    pub fn dispositivo(&self) -> Option<String> {
        self.flujo.dispositivo().map(|d| d.nombre)
    }
}

fn estado_de(flujo: &Flujo) -> EstadoSalida {
    match flujo.fase() {
        Fase::Activo => EstadoSalida::Activa,
        Fase::SinDispositivo => EstadoSalida::SinDispositivo,
        Fase::Error => EstadoSalida::Error,
    }
}

// ---------- Cable virtual ----------

/// Tu micrófono más los sonidos, por VB-CABLE.
pub struct SalidaCable {
    preferencia: Preferencia,
    mic: Arc<Flujo>,
    cable: Arc<Flujo>,
    salud: Arc<Salud>,
    limpiar: Arc<AtomicBool>,
    hilos: Hilos,
}

impl SalidaCable {
    /// `None` usa el micrófono predeterminado de Windows.
    pub fn new(microfono: Option<String>) -> Self {
        Self {
            preferencia: Arc::new(Mutex::new(microfono)),
            mic: Flujo::new(),
            cable: Flujo::new(),
            salud: Arc::default(),
            limpiar: Arc::default(),
            hilos: Hilos::default(),
        }
    }

    pub fn salud(&self) -> Arc<Salud> {
        self.salud.clone()
    }

    /// Un control para rehacer ambos flujos, como tras una desconexión.
    pub fn reabrir(&self) -> impl Fn() + Send + 'static {
        let (mic, cable) = (self.mic.clone(), self.cable.clone());
        move || {
            mic.reabrir();
            cable.reabrir();
        }
    }
}

impl SalidaAOtros for SalidaCable {
    fn abrir(&mut self, sonidos: Mezclador) -> Res<()> {
        let (mut entrada, mut voz) = microfono(self.salud.clone(), self.limpiar.clone())?;
        let mic = self.mic.clone();
        let h = hilo("microfono", move || {
            mic.supervisar(
                |id, sigue| mic.capturar(id, sigue, &mut |m| entrada.escribir(m)),
                || {},
            )
        })?;
        self.hilos.flujos.push((self.mic.clone(), h));
        let h = hilo_salida("cable", self.cable.clone(), sonidos, move |b| voz.leer(b))?;
        self.hilos.flujos.push((self.cable.clone(), h));
        let p = self.preferencia.clone();
        self.hilos.vigilante = Some(Vigilante::new(vec![
            (
                self.mic.clone(),
                Box::new(move || elegir_microfono(p.lock().unwrap().as_deref())),
            ),
            (self.cable.clone(), Box::new(cable)),
        ])?);
        Ok(())
    }

    fn limpiar_voz(&self, activo: bool) {
        self.limpiar.store(activo, Relaxed);
    }

    fn nivel_microfono(&self) -> f32 {
        self.salud.pico()
    }

    fn estado(&self) -> EstadoSalida {
        match (estado_de(&self.cable), self.mic.fase()) {
            (EstadoSalida::Activa, Fase::Activo) => EstadoSalida::Activa,
            (EstadoSalida::Activa, _) => EstadoSalida::SinMicrofono,
            (otro, _) => otro,
        }
    }

    fn elegir_microfono(&mut self, id: Option<String>) {
        *self.preferencia.lock().unwrap() = id;
        if let Some(v) = &self.hilos.vigilante {
            v.revisar();
        }
    }
}

// ---------- Prueba ----------

/// Escribe en memoria, al ritmo que pida la prueba. No necesita ningún dispositivo.
#[derive(Clone, Default)]
pub struct SalidaPrueba(Arc<Mutex<Option<(Mezclador, Limitador)>>>);

impl SalidaPrueba {
    pub fn avanzar(&self, bloques: usize) -> Vec<f32> {
        let mut dentro = self.0.lock().unwrap();
        let (mezclador, limitador) = dentro.as_mut().expect("la salida no está abierta");
        let mut todo = Vec::new();
        for _ in 0..bloques {
            let mut b: Bloque = [0.0; BLOQUE * 2];
            mezclador.sumar(&mut b);
            limitador.procesar(&mut b);
            todo.extend(b);
        }
        todo
    }
}

impl SalidaAOtros for SalidaPrueba {
    fn abrir(&mut self, sonidos: Mezclador) -> Res<()> {
        *self.0.lock().unwrap() = Some((sonidos, Limitador::default()));
        Ok(())
    }

    fn estado(&self) -> EstadoSalida {
        EstadoSalida::Activa
    }

    fn elegir_microfono(&mut self, _: Option<String>) {}

    fn limpiar_voz(&self, _: bool) {}

    fn nivel_microfono(&self) -> f32 {
        0.0
    }
}
