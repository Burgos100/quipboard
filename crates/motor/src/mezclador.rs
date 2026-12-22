//! Suma de voces para una salida. Cada salida tiene su propio mezclador, con su propio reloj.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use rtrb::{Consumer, Producer, RingBuffer};

use crate::{BLOQUE, Bloque};

pub type Id = u128;

/// Audio listo para sonar: 48 kHz, estéreo intercalado, 16 bits.
pub struct Sonido {
    pub id: Id,
    pub muestras: Vec<i16>,
    /// Normalización y volumen propio del sonido, ya en escala lineal.
    pub ganancia: f32,
}

impl Sonido {
    pub fn frames(&self) -> usize {
        self.muestras.len() / 2
    }
}

pub const MAX_VOCES: usize = 32;
/// Las que se están apagando también ocupan sitio.
const HUECOS: usize = MAX_VOCES * 2;
/// 10 ms.
const FUNDIDO: usize = 480;
const COLA: usize = 256;

enum Orden {
    Sonar(Arc<Sonido>),
    Detener(Id),
    CortarTodo,
}

struct Voz {
    sonido: Arc<Sonido>,
    pos: usize,
    /// Frames que le quedan si se está apagando.
    fundido: Option<usize>,
}

impl Voz {
    fn apagar(&mut self) {
        self.fundido.get_or_insert(FUNDIDO);
    }

    fn terminada(&self) -> bool {
        self.pos >= self.sonido.frames() || self.fundido == Some(0)
    }

    fn sumar(&mut self, bloque: &mut Bloque) {
        let g = self.sonido.ganancia / 32_768.0;
        let resto = self.sonido.muestras[self.pos * 2..].chunks_exact(2);
        for (b, m) in bloque.chunks_exact_mut(2).zip(resto) {
            let g = match &mut self.fundido {
                None => g,
                Some(0) => break,
                Some(quedan) => {
                    *quedan -= 1;
                    g * *quedan as f32 / FUNDIDO as f32
                }
            };
            b[0] += m[0] as f32 * g;
            b[1] += m[1] as f32 * g;
        }
        self.pos = (self.pos + BLOQUE).min(self.sonido.frames());
    }
}

/// Lado del hilo de audio. No reserva ni libera memoria: devuelve los sonidos usados al `Mando`.
pub struct Mezclador {
    ordenes: Consumer<Orden>,
    usados: Producer<Arc<Sonido>>,
    voces: Vec<Voz>,
    volumen: Arc<AtomicU32>,
    volumen_actual: f32,
}

/// Lado de la aplicación.
pub struct Mando {
    ordenes: Producer<Orden>,
    usados: Consumer<Arc<Sonido>>,
    volumen: Arc<AtomicU32>,
}

pub fn mezclador() -> (Mando, Mezclador) {
    let (tx, rx) = RingBuffer::new(COLA);
    let (tx_usados, rx_usados) = RingBuffer::new(COLA);
    let volumen = Arc::new(AtomicU32::new(1f32.to_bits()));
    let mando = Mando { ordenes: tx, usados: rx_usados, volumen: volumen.clone() };
    let mezclador = Mezclador {
        ordenes: rx,
        usados: tx_usados,
        voces: Vec::with_capacity(HUECOS),
        volumen,
        volumen_actual: 1.0,
    };
    (mando, mezclador)
}

impl Mando {
    /// Si la cola está llena la orden se pierde: tocar tarde sería peor que no tocar.
    fn enviar(&mut self, orden: Orden) {
        while self.usados.pop().is_ok() {}
        let _ = self.ordenes.push(orden);
    }

    pub fn sonar(&mut self, sonido: Arc<Sonido>) {
        self.enviar(Orden::Sonar(sonido));
    }

    pub fn detener(&mut self, id: Id) {
        self.enviar(Orden::Detener(id));
    }

    pub fn cortar_todo(&mut self) {
        self.enviar(Orden::CortarTodo);
    }

    /// De 0 (silencio) a 1 (sin cambios).
    pub fn volumen(&self, v: f32) {
        let v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        self.volumen.store(v.to_bits(), Relaxed);
    }
}

impl Mezclador {
    /// Suma las voces a lo que ya tenga el bloque.
    pub fn sumar(&mut self, bloque: &mut Bloque) {
        // Con los huecos llenos, las órdenes esperan en la cola.
        while self.voces.len() < HUECOS {
            match self.ordenes.pop() {
                Ok(Orden::Sonar(sonido)) => {
                    let activas = self.voces.iter().filter(|v| v.fundido.is_none()).count();
                    if activas >= MAX_VOCES
                        && let Some(v) = self.voces.iter_mut().find(|v| v.fundido.is_none())
                    {
                        v.apagar();
                    }
                    self.voces.push(Voz { sonido, pos: 0, fundido: None });
                }
                Ok(Orden::Detener(id)) => {
                    self.voces.iter_mut().filter(|v| v.sonido.id == id).for_each(Voz::apagar)
                }
                Ok(Orden::CortarTodo) => self.voces.iter_mut().for_each(Voz::apagar),
                Err(_) => break,
            }
        }

        let mut suma: Bloque = [0.0; BLOQUE * 2];
        for v in &mut self.voces {
            v.sumar(&mut suma);
        }
        // El volumen cambia de a poco dentro del bloque para que no se oiga un salto.
        let destino = f32::from_bits(self.volumen.load(Relaxed));
        let paso = (destino - self.volumen_actual) / BLOQUE as f32;
        for (b, s) in bloque.chunks_exact_mut(2).zip(suma.chunks_exact(2)) {
            self.volumen_actual += paso;
            b[0] += s[0] * self.volumen_actual;
            b[1] += s[1] * self.volumen_actual;
        }
        self.volumen_actual = destino;

        let mut i = 0;
        while i < self.voces.len() {
            if self.voces[i].terminada() && !self.usados.is_full() {
                // `remove` y no `swap_remove`: el orden dice cuál es la más antigua.
                let _ = self.usados.push(self.voces.remove(i).sonido);
            } else {
                i += 1;
            }
        }
    }

    /// Olvida lo pendiente mientras no hay dispositivo; al volver no debe sonar todo de golpe.
    /// Libera memoria: no llamar con el flujo en marcha.
    pub fn descartar(&mut self) {
        while self.ordenes.pop().is_ok() {}
        self.voces.clear();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn constante(id: Id, nivel: f32, frames: usize) -> Arc<Sonido> {
        let muestras = vec![(nivel * 32_768.0) as i16; frames * 2];
        Arc::new(Sonido { id, muestras, ganancia: 1.0 })
    }

    fn bloque(m: &mut Mezclador) -> Bloque {
        let mut b = [0.0; BLOQUE * 2];
        m.sumar(&mut b);
        b
    }

    #[test]
    fn suma_y_termina_donde_debe() {
        let (mut mando, mut m) = mezclador();
        mando.sonar(constante(1, 0.25, BLOQUE + 10));
        mando.sonar(constante(2, 0.5, BLOQUE));
        assert_eq!(bloque(&mut m), [0.75; BLOQUE * 2]);
        let b = bloque(&mut m);
        assert_eq!((b[19], b[20]), (0.25, 0.0));
        assert!(m.voces.is_empty());
    }

    #[test]
    fn los_volumenes_son_independientes() {
        let (mut mando_a, mut a) = mezclador();
        let (mut mando_b, mut b) = mezclador();
        mando_a.volumen(0.0);
        for mando in [&mut mando_a, &mut mando_b] {
            mando.sonar(constante(1, 0.5, 48_000));
        }
        bloque(&mut a);
        bloque(&mut b);
        assert_eq!(bloque(&mut a), [0.0; BLOQUE * 2]);
        assert_eq!(bloque(&mut b), [0.5; BLOQUE * 2]);
    }

    #[test]
    fn cortar_todo_baja_sin_saltos() {
        let (mut mando, mut m) = mezclador();
        mando.sonar(constante(1, 0.9, 48_000));
        let mut anterior = bloque(&mut m)[BLOQUE * 2 - 1];
        mando.cortar_todo();
        for _ in 0..3 {
            for v in bloque(&mut m).iter().step_by(2) {
                assert!((v - anterior).abs() < 0.005);
                anterior = *v;
            }
        }
        assert_eq!(anterior, 0.0);
        assert!(m.voces.is_empty());
    }

    #[test]
    fn detener_afecta_solo_a_su_sonido() {
        let (mut mando, mut m) = mezclador();
        mando.sonar(constante(1, 0.25, 48_000));
        mando.sonar(constante(2, 0.5, 48_000));
        mando.detener(1);
        for _ in 0..3 {
            bloque(&mut m);
        }
        assert_eq!(bloque(&mut m), [0.5; BLOQUE * 2]);
    }

    #[test]
    fn al_pasar_el_maximo_se_corta_la_mas_antigua() {
        let (mut mando, mut m) = mezclador();
        for id in 0..MAX_VOCES as Id + 1 {
            mando.sonar(constante(id, 0.01, 48_000));
        }
        for _ in 0..3 {
            bloque(&mut m);
        }
        assert_eq!(m.voces.len(), MAX_VOCES);
        assert_eq!(m.voces[0].sonido.id, 1);
    }

    #[test]
    fn devuelve_la_memoria_al_mando() {
        let (mut mando, mut m) = mezclador();
        let s = constante(1, 0.1, BLOQUE);
        for _ in 0..COLA * 3 {
            mando.sonar(s.clone());
            bloque(&mut m);
        }
        mando.cortar_todo();
        assert_eq!(Arc::strong_count(&s), 1);
    }
}
