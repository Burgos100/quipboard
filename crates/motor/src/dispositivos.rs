//! Qué dispositivos hay y cuál toca usar. Exige COM iniciado en el hilo que llama.

use wasapi::{Device, DeviceEnumerator, Direction};

use crate::Res;

#[derive(Clone, Debug, PartialEq)]
pub struct Dispositivo {
    pub id: String,
    pub nombre: String,
}

impl Dispositivo {
    fn de(d: &Device) -> Res<Self> {
        Ok(Self { id: d.get_id()?, nombre: d.get_friendlyname()? })
    }

    /// Se mira el adaptador, entre paréntesis: el usuario puede renombrar el resto.
    pub fn es_cable(&self) -> bool {
        self.nombre.contains("VB-Audio")
    }
}

fn listar(dir: Direction) -> Res<Vec<Dispositivo>> {
    let coleccion = DeviceEnumerator::new()?.get_device_collection(dir)?;
    // Uno que desaparece mientras se lista no debe ocultar a los demás.
    Ok(coleccion.into_iter().flatten().filter_map(|d| Dispositivo::de(&d).ok()).collect())
}

/// Micrófonos elegibles. El cable no aparece: elegirlo crearía un bucle.
pub fn microfonos() -> Res<Vec<Dispositivo>> {
    Ok(listar(Direction::Capture)?.into_iter().filter(|d| !d.es_cable()).collect())
}

/// Salidas elegibles para oírse. El cable no aparece: duplicaría los sonidos.
pub fn auriculares() -> Res<Vec<Dispositivo>> {
    Ok(listar(Direction::Render)?.into_iter().filter(|d| !d.es_cable()).collect())
}

fn predeterminado(dir: Direction) -> Option<Dispositivo> {
    Dispositivo::de(&DeviceEnumerator::new().ok()?.get_default_device(dir).ok()?).ok()
}

/// El extremo del cable donde se escribe.
pub(crate) fn cable() -> Option<Dispositivo> {
    listar(Direction::Render).ok()?.into_iter().find(|d| d.es_cable() && !d.nombre.contains("16"))
}

/// El extremo del cable que se elige en Discord.
pub(crate) fn cable_como_microfono() -> Option<Dispositivo> {
    listar(Direction::Capture).ok()?.into_iter().find(|d| d.es_cable() && !d.nombre.contains("16"))
}

/// Están los dos extremos de VB-CABLE.
pub fn hay_cable() -> bool {
    cable().is_some() && cable_como_microfono().is_some()
}

/// Al instalarse, el cable puede quedar como altavoz de Windows, y el PC se queda mudo.
pub fn el_altavoz_es_el_cable() -> bool {
    predeterminado(Direction::Render).is_some_and(|d| d.es_cable())
}

/// El micrófono pedido o, si no se pidió ninguno, el predeterminado.
/// Si el pedido no está, nada: hablar por otro micrófono sin avisar sería una mala sorpresa.
pub(crate) fn elegir_microfono(pedido: Option<&str>) -> Option<Dispositivo> {
    elegir(pedido, microfonos().ok()?, predeterminado(Direction::Capture), false)
}

/// Los auriculares pedidos; si no están, la salida predeterminada.
pub(crate) fn elegir_auriculares(pedido: Option<&str>) -> Option<Dispositivo> {
    elegir(pedido, auriculares().ok()?, predeterminado(Direction::Render), true)
}

fn elegir(
    pedido: Option<&str>,
    presentes: Vec<Dispositivo>,
    predeterminado: Option<Dispositivo>,
    aceptar_otro: bool,
) -> Option<Dispositivo> {
    if let Some(id) = pedido {
        let encontrado = presentes.into_iter().find(|d| d.id == id);
        if encontrado.is_some() || !aceptar_otro {
            return encontrado;
        }
    }
    predeterminado.filter(|d| !d.es_cable())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn d(id: &str, nombre: &str) -> Dispositivo {
        Dispositivo { id: id.into(), nombre: nombre.into() }
    }

    #[test]
    fn reglas_de_eleccion() {
        let usb = d("usb", "Auriculares USB");
        let hdmi = d("hdmi", "Monitor");
        let cable = d("cable", "CABLE Output (VB-Audio Virtual Cable)");
        let presentes = || vec![usb.clone(), hdmi.clone()];

        assert_eq!(elegir(Some("usb"), presentes(), Some(hdmi.clone()), false), Some(usb.clone()));
        assert_eq!(elegir(None, presentes(), Some(hdmi.clone()), false), Some(hdmi.clone()));
        // Pedido ausente: los auriculares pasan al predeterminado; el micrófono, no.
        assert_eq!(elegir(Some("x"), presentes(), Some(hdmi.clone()), true), Some(hdmi.clone()));
        assert_eq!(elegir(Some("x"), presentes(), Some(hdmi.clone()), false), None);
        // El cable nunca, ni pedido ni predeterminado.
        assert_eq!(elegir(None, presentes(), Some(cable.clone()), true), None);
        assert_eq!(elegir(Some("cable"), presentes(), Some(cable), false), None);
    }
}
