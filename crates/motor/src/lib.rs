//! Motor de audio de Quipboard. No sabe nada de ventanas, atajos ni archivos de configuración.
//!
//! Todo el audio interno va a 48 kHz, estéreo intercalado, `f32`.

pub mod captura;
pub mod dispositivos;
pub mod efectos;
mod flujo;
pub mod importar;
pub mod limitador;
pub mod mezclador;
pub mod microfono;
pub mod prueba;
pub mod salida;

use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mezclador::{Id, Mando, Sonido, mezclador};
use salida::{EstadoSalida, Monitor, SalidaAOtros};
pub use wasapi::initialize_mta as iniciar_com;

pub type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub const HZ: usize = 48_000;
/// Frames por bloque de mezcla (5 ms).
pub const BLOQUE: usize = 240;
pub type Bloque = [f32; BLOQUE * 2];

/// Qué hacer al pulsar un sonido que ya suena.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum AlRepetir {
    #[default]
    Reiniciar,
    Superponer,
    Detener,
}

pub struct Motor {
    para_mi: Option<(Monitor, Mando)>,
    otros: Box<dyn SalidaAOtros>,
    para_otros: Mando,
    /// Cuándo empezó cada sonido y cuánto dura. Se decide aquí, y no en cada salida, para que
    /// ambas hagan siempre lo mismo.
    sonando: HashMap<Id, (Instant, Duration)>,
}

impl Motor {
    /// Los dispositivos que falten no son un error: se usan en cuanto aparezcan.
    pub fn new(monitor: Option<Monitor>, mut otros: Box<dyn SalidaAOtros>) -> Res<Self> {
        let (para_otros, m) = mezclador();
        otros.abrir(m)?;
        let para_mi = match monitor {
            Some(mut monitor) => {
                let (mando, m) = mezclador();
                monitor.abrir(m)?;
                Some((monitor, mando))
            }
            None => None,
        };
        Ok(Self { para_mi, otros, para_otros, sonando: HashMap::new() })
    }

    fn cada_mando(&mut self, mut f: impl FnMut(&mut Mando)) {
        f(&mut self.para_otros);
        if let Some((_, mando)) = &mut self.para_mi {
            f(mando);
        }
    }

    pub fn sonar(&mut self, sonido: &Arc<Sonido>, al_repetir: AlRepetir) {
        let ya_suena = self.progreso(sonido.id).is_some();
        if ya_suena && al_repetir != AlRepetir::Superponer {
            self.detener(sonido.id);
            if al_repetir == AlRepetir::Detener {
                return;
            }
        }
        self.cada_mando(|m| m.sonar(sonido.clone()));
        let duracion = Duration::from_secs_f64(sonido.frames() as f64 / HZ as f64);
        self.sonando.insert(sonido.id, (Instant::now(), duracion));
    }

    /// Solo en tus auriculares: los demás no lo oyen.
    pub fn sonar_para_mi(&mut self, sonido: &Arc<Sonido>) {
        if let Some((_, mando)) = &mut self.para_mi {
            mando.sonar(sonido.clone());
        }
    }

    pub fn detener(&mut self, id: Id) {
        self.cada_mando(|m| m.detener(id));
        self.sonando.remove(&id);
    }

    /// Los sonidos se apagan en 10 ms. El micrófono sigue.
    pub fn cortar_todo(&mut self) {
        self.cada_mando(Mando::cortar_todo);
        self.sonando.clear();
    }

    /// De 0 a 1 mientras suena.
    pub fn progreso(&self, id: Id) -> Option<f32> {
        let (inicio, duracion) = self.sonando.get(&id)?;
        let p = inicio.elapsed().as_secs_f32() / duracion.as_secs_f32();
        (p < 1.0).then_some(p)
    }

    pub fn volumen_para_mi(&self, v: f32) {
        if let Some((_, mando)) = &self.para_mi {
            mando.volumen(v);
        }
    }

    pub fn volumen_para_los_demas(&self, v: f32) {
        self.para_otros.volumen(v);
    }

    pub fn elegir_microfono(&mut self, id: Option<String>) {
        self.otros.elegir_microfono(id);
    }

    pub fn limpiar_voz(&self, activo: bool) {
        self.otros.limpiar_voz(activo);
    }

    pub fn elegir_auriculares(&mut self, id: Option<String>) {
        if let Some((monitor, _)) = &mut self.para_mi {
            monitor.elegir(id);
        }
    }

    /// Pico de tu voz desde la última consulta, de 0 a 1.
    pub fn nivel_microfono(&self) -> f32 {
        self.otros.nivel_microfono()
    }

    pub fn estado_para_los_demas(&self) -> EstadoSalida {
        self.otros.estado()
    }

    pub fn monitor(&self) -> Option<&Monitor> {
        self.para_mi.as_ref().map(|(m, _)| m)
    }
}
