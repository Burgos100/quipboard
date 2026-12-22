//! Últimos segundos de audio en memoria, con los huecos rellenos de silencio.

use std::collections::VecDeque;

use crate::audio::HZ;

const SEGUNDOS: usize = 10;
const MUESTRAS: usize = SEGUNDOS * HZ * 2;
/// Diferencias menores entre marcas de tiempo son variación normal, no silencio (20 ms).
const TOLERANCIA: u64 = 200_000;

pub struct Anillo {
    datos: VecDeque<f32>,
    /// Cuándo termina lo guardado, en unidades de 100 ns.
    fin: Option<u64>,
}

impl Anillo {
    pub fn new() -> Self {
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

    pub fn escribir(&mut self, muestras: &[f32], marca: u64) {
        self.rellenar_hasta(marca);
        self.agregar(muestras.iter().copied());
        let duracion = (muestras.len() / 2) as u64 * 10_000_000 / HZ as u64;
        self.fin = Some(self.fin.unwrap_or(marca).max(marca) + duracion);
    }

    /// Copia de los últimos segundos hasta `ahora`.
    pub fn copiar(&mut self, ahora: u64) -> Vec<f32> {
        self.rellenar_hasta(ahora);
        self.datos.iter().copied().collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn conserva_solo_lo_ultimo() {
        let mut a = Anillo::new();
        for s in 0..12u64 {
            a.escribir(&vec![s as f32; HZ * 2], s * 10_000_000);
        }
        let v = a.copiar(12 * 10_000_000);
        assert_eq!(v.len(), MUESTRAS);
        assert_eq!((v[0], v[MUESTRAS - 1]), (2.0, 11.0));
    }

    #[test]
    fn los_huecos_son_silencio() {
        let mut a = Anillo::new();
        a.escribir(&vec![1.0; HZ * 2], 0);
        a.escribir(&vec![1.0; HZ * 2], 3 * 10_000_000);
        let v = a.copiar(5 * 10_000_000);
        assert_eq!(v.len(), 5 * HZ * 2);
        let nivel = |s: usize| v[s * HZ * 2 + HZ];
        assert_eq!([0, 1, 2, 3, 4].map(nivel), [1.0, 0.0, 0.0, 1.0, 0.0]);
    }

    #[test]
    fn un_hueco_enorme_no_desborda() {
        let mut a = Anillo::new();
        a.escribir(&[1.0; 960], 0);
        assert_eq!(a.copiar(100_000 * 10_000_000), vec![0.0; MUESTRAS]);
    }
}
