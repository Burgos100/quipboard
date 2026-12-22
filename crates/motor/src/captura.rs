//! Los últimos segundos de lo que suena en el PC, sin los sonidos de la propia app.
//! Solo vive en memoria: guardarlo es decisión de quien llama.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use crate::dispositivos::Dispositivo;
use crate::flujo::{Fase, Flujo, hilo};
use crate::importar::{Importado, preparar};
use crate::{HZ, Res};

pub const SEGUNDOS: usize = 10;
const MUESTRAS: usize = SEGUNDOS * HZ * 2;
/// Diferencias menores entre marcas de tiempo son variación normal, no silencio (20 ms).
const TOLERANCIA: u64 = 200_000;
/// Por debajo de esto se considera silencio (-60 dBFS).
const SILENCIO: f32 = 0.001;

/// Un búfer con la memoria ya reservada, para que el hilo de audio solo copie.
type Pedido = (Vec<f32>, SyncSender<Vec<f32>>);

/// Graba en memoria mientras exista; al soltarla se cierra el flujo y se olvida todo.
pub struct Captura {
    flujo: Arc<Flujo>,
    pedidos: Sender<Pedido>,
    hilo: Option<JoinHandle<()>>,
}

impl Captura {
    pub fn new() -> Res<Self> {
        let flujo = Flujo::new();
        // Este flujo no depende de un dispositivo: sigue a lo que suene donde suene.
        flujo.apuntar(Some(Dispositivo { id: String::new(), nombre: "PC".into() }));
        let (pedidos, rx) = channel();
        let f = flujo.clone();
        // Dos cierres lo usan, nunca a la vez y siempre en este hilo.
        let anillo = RefCell::new(Anillo::new());
        let h = hilo("captura", move || {
            f.supervisar(
                |_, sigue| {
                    f.capturar_pc(
                        sigue,
                        &mut |m, marca| anillo.borrow_mut().escribir(m, marca),
                        &mut || atender(&rx, &mut anillo.borrow_mut()),
                    )
                },
                || {},
            )
        })?;
        Ok(Self { flujo, pedidos, hilo: Some(h) })
    }

    pub fn activa(&self) -> bool {
        self.flujo.fase() == Fase::Activo
    }

    /// Lo último que sonó, sin silencios en los extremos.
    pub fn ultimos(&self) -> Res<Importado> {
        let (tx, rx) = sync_channel(1);
        let fallo = "Windows no está dejando capturar el sonido del PC. Inténtalo de nuevo.";
        self.pedidos.send((Vec::with_capacity(MUESTRAS), tx)).map_err(|_| fallo)?;
        let datos = rx.recv_timeout(Duration::from_secs(1)).map_err(|_| fallo)?;
        let util = recortar(&datos);
        if util.is_empty() {
            return Err(format!("En los últimos {SEGUNDOS} segundos no sonó nada.").into());
        }
        preparar(util)
    }
}

impl Drop for Captura {
    fn drop(&mut self) {
        self.flujo.terminar();
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

fn atender(pedidos: &Receiver<Pedido>, anillo: &mut Anillo) {
    while let Ok((mut destino, respuesta)) = pedidos.try_recv() {
        anillo.copiar(ahora(), &mut destino);
        let _ = respuesta.try_send(destino);
    }
}

/// Reloj de Windows en unidades de 100 ns, el mismo que usan las marcas de WASAPI.
fn ahora() -> u64 {
    let (mut t, mut f) = (0i64, 1i64);
    // SAFETY: ambos punteros son válidos durante la llamada.
    unsafe {
        let _ = QueryPerformanceCounter(&mut t);
        let _ = QueryPerformanceFrequency(&mut f);
    }
    (t as i128 * 10_000_000 / f as i128) as u64
}

fn recortar(estereo: &[f32]) -> &[f32] {
    let suena = |m: &f32| m.abs() > SILENCIO;
    match (estereo.iter().position(suena), estereo.iter().rposition(suena)) {
        // Frames completos, para no intercambiar los canales.
        (Some(a), Some(b)) => &estereo[a & !1..(b | 1) + 1],
        _ => &[],
    }
}

struct Anillo {
    datos: VecDeque<f32>,
    /// Cuándo termina lo guardado, en unidades de 100 ns.
    fin: Option<u64>,
}

impl Anillo {
    fn new() -> Self {
        Self { datos: VecDeque::with_capacity(MUESTRAS), fin: None }
    }

    fn agregar(&mut self, muestras: impl ExactSizeIterator<Item = f32>) {
        let sobran = (self.datos.len() + muestras.len()).saturating_sub(MUESTRAS);
        self.datos.drain(..sobran.min(self.datos.len()));
        self.datos.extend(muestras);
    }

    /// Silencio desde el final de lo guardado hasta `marca`.
    fn rellenar_hasta(&mut self, marca: u64) {
        if let Some(fin) = self.fin
            && marca > fin + TOLERANCIA
        {
            let frames = ((marca - fin) as usize * HZ / 10_000_000).min(SEGUNDOS * HZ);
            self.agregar((0..frames * 2).map(|_| 0.0));
            self.fin = Some(marca);
        }
    }

    fn escribir(&mut self, muestras: &[f32], marca: u64) {
        self.rellenar_hasta(marca);
        self.agregar(muestras.iter().copied());
        let duracion = (muestras.len() / 2) as u64 * 10_000_000 / HZ as u64;
        self.fin = Some(self.fin.unwrap_or(marca).max(marca) + duracion);
    }

    /// Los últimos segundos hasta `ahora`.
    fn copiar(&mut self, ahora: u64, destino: &mut Vec<f32>) {
        self.rellenar_hasta(ahora);
        destino.extend(self.datos.iter());
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const S: u64 = 10_000_000;

    fn copiar(a: &mut Anillo, ahora: u64) -> Vec<f32> {
        let mut v = Vec::new();
        a.copiar(ahora, &mut v);
        v
    }

    #[test]
    fn conserva_solo_lo_ultimo() {
        let mut a = Anillo::new();
        for s in 0..12u64 {
            a.escribir(&vec![s as f32; HZ * 2], s * S);
        }
        let v = copiar(&mut a, 12 * S);
        assert_eq!(v.len(), MUESTRAS);
        assert_eq!((v[0], v[MUESTRAS - 1]), (2.0, 11.0));
    }

    #[test]
    fn los_huecos_son_silencio() {
        let mut a = Anillo::new();
        a.escribir(&vec![1.0; HZ * 2], 0);
        a.escribir(&vec![1.0; HZ * 2], 3 * S);
        let v = copiar(&mut a, 5 * S);
        assert_eq!(v.len(), 5 * HZ * 2);
        assert_eq!([0, 1, 2, 3, 4].map(|s| v[s * HZ * 2 + HZ]), [1.0, 0.0, 0.0, 1.0, 0.0]);
        assert_eq!(copiar(&mut a, 100_000 * S), vec![0.0; MUESTRAS]);
    }

    #[test]
    fn recorta_los_extremos_en_frames_completos() {
        assert_eq!(recortar(&[0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.4, 0.0, 0.0, 0.0]), [
            0.0, 0.5, 0.0, 0.0, 0.4, 0.0
        ]);
        assert!(recortar(&[0.0005; 8]).is_empty());
    }
}
