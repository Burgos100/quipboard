//! Sonidos, categorías y ajustes en disco. Perder la biblioteca del usuario es el peor fallo posible.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use motor::{HZ, efectos};
use motor::importar::{Importado, ganancia_de, importar, importar_datos};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type Res<T> = Result<T, String>;

const VERSION: u32 = 1;

/// Desde y hasta dónde suena, en milisegundos.
pub type Recorte = (u32, u32);
/// Un trozo más corto casi no se oye.
const RECORTE_MINIMO_MS: u32 = 100;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    Mostaza,
    Teja,
    Musgo,
    Petroleo,
    Ciruela,
    Arena,
    Coral,
    Hielo,
}

/// Orden en que se reparten a los sonidos nuevos: vecinos bien distintos.
const REPARTO: [Color; 8] = [
    Color::Teja,
    Color::Arena,
    Color::Petroleo,
    Color::Mostaza,
    Color::Ciruela,
    Color::Hielo,
    Color::Coral,
    Color::Musgo,
];

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Repetir {
    #[default]
    Reiniciar,
    Superponer,
    Detener,
}

/// Cómo se transforma al cargarlo. Igual que el recorte, no toca el archivo.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Efectos {
    /// En semitonos.
    tono: i8,
    velocidad: f32,
    eco: bool,
    saturar: bool,
}

impl Default for Efectos {
    fn default() -> Self {
        Self { tono: 0, velocidad: 1.0, eco: false, saturar: false }
    }
}

impl Efectos {
    pub fn valido(self) -> Self {
        let velocidad = if self.velocidad.is_finite() { self.velocidad.clamp(0.5, 2.0) } else { 1.0 };
        Self { tono: self.tono.clamp(-12, 12), velocidad, ..self }
    }

    fn aplicar(self, muestras: Vec<i16>) -> Res<Vec<i16>> {
        if self == Self::default() {
            return Ok(muestras);
        }
        let mut v: Vec<f32> = muestras.iter().map(|m| f32::from(*m) / 32_768.0).collect();
        if self.tono != 0 || self.velocidad != 1.0 {
            v = efectos::tono_y_velocidad(v, self.tono.into(), self.velocidad)
                .map_err(|e| format!("No se pudo aplicar el efecto: {e}"))?;
        }
        if self.saturar {
            efectos::saturar(&mut v);
        }
        if self.eco {
            efectos::eco(&mut v);
        }
        // El eco se suma al original: si no cabe, baja todo en vez de recortar las puntas.
        let pico = v.iter().fold(1f32, |p, m| p.max(m.abs()));
        Ok(v.into_iter().map(|m| (m / pico * 32_767.0) as i16).collect())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Sonido {
    pub id: Uuid,
    pub nombre: String,
    pub color: Color,
    pub categoria: Option<Uuid>,
    pub duracion_ms: u32,
    pub volumen_db: f32,
    pub ganancia_normalizacion_db: f32,
    pub normalizar: bool,
    pub al_repetir: Repetir,
    #[serde(default)]
    pub atajo: Option<String>,
    /// Un emoji, o una imagen pequeña como `data:`.
    #[serde(default)]
    pub emoji: Option<String>,
    #[serde(default)]
    pub favorito: bool,
    /// Número del sonido en Discord, para no agregarlo dos veces.
    #[serde(default)]
    pub discord: Option<String>,
    /// El archivo se guarda entero: el recorte siempre se puede deshacer.
    #[serde(default)]
    pub recorte: Option<Recorte>,
    #[serde(default)]
    pub efectos: Efectos,
}

impl Sonido {
    pub fn suena_ms(&self) -> u32 {
        let base = self.recorte.map_or(self.duracion_ms, |(desde, hasta)| hasta.saturating_sub(desde));
        let cola = if self.efectos.eco { efectos::COLA_ECO_MS } else { 0 };
        (base as f32 / self.efectos.velocidad) as u32 + cola
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Categoria {
    pub id: Uuid,
    pub nombre: String,
    /// Imagen pequeña como `data:`.
    #[serde(default)]
    pub icono: Option<String>,
}

/// Lo que se puede cambiar de un sonido desde la ventana.
#[derive(Deserialize)]
pub struct Cambios {
    nombre: String,
    color: Color,
    categoria: Option<Uuid>,
    volumen_db: f32,
    normalizar: bool,
    al_repetir: Repetir,
    atajo: Option<String>,
    emoji: Option<String>,
    #[serde(default)]
    favorito: bool,
    #[serde(default)]
    recorte: Option<Recorte>,
    #[serde(default)]
    efectos: Efectos,
}

/// Lo que se sabe de un sonido elegido en la pantalla de Discord.
#[derive(Deserialize)]
pub struct DeDiscord {
    id: String,
    pub nombre: String,
    emoji: Option<String>,
    servidor: String,
    icono: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Datos {
    version: u32,
    categorias: Vec<Categoria>,
    sonidos: Vec<Sonido>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Ajustes {
    /// Posición del deslizador, de 0 a 1.
    pub volumen_mi: f32,
    pub volumen_demas: f32,
    pub microfono: Option<String>,
    pub auriculares: Option<String>,
    /// Quitar el ruido de fondo del micrófono, para no necesitar el filtro de Discord.
    pub limpiar_voz: bool,
    pub bandeja_explicada: bool,
    /// Recordar los últimos segundos de lo que suena en el PC. Apagado hasta que el usuario lo pida.
    pub captura: bool,
    pub atajo_cortar: Option<String>,
    pub atajo_guardar: Option<String>,
    pub atajo_rueda: Option<String>,
    /// Clave de los celulares que pueden usarse de mando. Sin ella, el servidor está apagado.
    pub celular: Option<Uuid>,
    /// Paso pendiente de la guía de primer arranque; al terminar pasa del último.
    pub guia: u8,
}

impl Default for Ajustes {
    fn default() -> Self {
        Self {
            volumen_mi: 0.6,
            volumen_demas: 0.8,
            microfono: None,
            auriculares: None,
            limpiar_voz: false,
            bandeja_explicada: false,
            captura: false,
            atajo_cortar: None,
            atajo_guardar: None,
            atajo_rueda: None,
            celular: None,
            guia: 0,
        }
    }
}

/// Un atajo asignado: `clave` es el id del sonido, `cortar`, `guardar` o `rueda`.
pub struct Atajo {
    pub clave: String,
    pub nombre: String,
    pub atajo: String,
}

pub struct Biblioteca {
    carpeta: PathBuf,
    datos: Datos,
    pub ajustes: Ajustes,
    /// Algo que el usuario debe saber sobre lo que pasó al abrir.
    pub aviso: Option<String>,
    solo_lectura: bool,
    /// Cuántas veces se tocó cada sonido. Va en su propio archivo: cambia mucho y se puede perder.
    usos: HashMap<Uuid, u32>,
    usos_sin_guardar: bool,
}

// ---------- Archivos ----------

enum Leido<T> {
    Bien(T),
    Falta,
    Danado,
}

fn leer<T: DeserializeOwned>(ruta: &Path) -> Leido<T> {
    match fs::read(ruta) {
        Ok(b) => serde_json::from_slice(&b).map_or(Leido::Danado, Leido::Bien),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Leido::Falta,
        Err(_) => Leido::Danado,
    }
}

/// Escribe al lado y luego renombra: un corte de luz deja la versión anterior o la nueva, entera.
fn guardar<T: Serialize>(ruta: &Path, valor: &T) -> Res<()> {
    let hacer = || -> std::io::Result<()> {
        let nuevo = ruta.with_extension("nuevo.json");
        let mut f = File::create(&nuevo)?;
        f.write_all(&serde_json::to_vec_pretty(valor)?)?;
        f.sync_all()?;
        drop(f);
        if ruta.exists() {
            fs::rename(ruta, ruta.with_extension("bak.json"))?;
        }
        fs::rename(&nuevo, ruta)
    };
    hacer().map_err(|e| format!("No se pudo guardar: {e}"))
}

fn escribir_wav(ruta: &Path, muestras: &[i16]) -> Res<()> {
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: HZ as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let hacer = || -> hound::Result<()> {
        let mut wav = hound::WavWriter::create(ruta, spec)?;
        let mut w = wav.get_i16_writer(muestras.len() as u32);
        muestras.iter().for_each(|m| w.write_sample(*m));
        w.flush()?;
        wav.finalize()
    };
    hacer().map_err(|e| format!("No se pudo guardar el sonido: {e}"))
}

fn nombre_valido(nombre: &str) -> Res<String> {
    let nombre: String = nombre.trim().chars().take(60).collect();
    if nombre.is_empty() { Err("Escribe un nombre.".into()) } else { Ok(nombre) }
}

// shortcut: las imágenes van dentro del JSON, que se reescribe entero en cada cambio; pasarlas a
// archivos si alguien reúne miles de sonidos.
fn imagen_valida(i: Option<String>) -> Option<String> {
    i.filter(|i| i.starts_with("data:image/") && i.len() <= 64 * 1024)
}

fn emoji_valido(e: Option<String>) -> Option<String> {
    let e = e?.trim().to_string();
    if e.starts_with("data:") {
        return imagen_valida(Some(e));
    }
    // Una familia o una bandera son un solo emoji hecho de varios caracteres.
    (!e.is_empty() && e.chars().count() <= 12).then_some(e)
}

// ---------- Biblioteca ----------

impl Biblioteca {
    pub fn abrir(carpeta: PathBuf) -> Res<Self> {
        fs::create_dir_all(carpeta.join("sonidos"))
            .map_err(|e| format!("No se pudo crear la carpeta de datos: {e}"))?;
        let ruta = carpeta.join("biblioteca.json");
        let copia = ruta.with_extension("bak.json");
        let vacia = Datos { version: VERSION, categorias: vec![], sonidos: vec![] };
        let mut aviso = None;
        let datos = match leer::<Datos>(&ruta) {
            Leido::Bien(d) => d,
            principal => {
                let danado = matches!(principal, Leido::Danado);
                if danado {
                    // Se aparta en vez de pisarla: quizá se pueda rescatar a mano.
                    let apartada = carpeta.join(format!("biblioteca.danada-{}.json", Uuid::new_v4()));
                    fs::rename(&ruta, apartada)
                        .map_err(|e| format!("No se pudo leer la biblioteca: {e}"))?;
                }
                match leer::<Datos>(&copia) {
                    Leido::Bien(d) => {
                        aviso = Some(
                            "La biblioteca estaba dañada. Se recuperó la copia anterior; puede \
                             faltar tu último cambio."
                                .into(),
                        );
                        d
                    }
                    Leido::Falta if !danado => vacia,
                    _ => {
                        aviso = Some(
                            "La biblioteca estaba dañada y no se pudo recuperar. Tus audios siguen \
                             en la carpeta «sonidos»."
                                .into(),
                        );
                        vacia
                    }
                }
            }
        };
        let solo_lectura = datos.version > VERSION;
        if solo_lectura {
            aviso = Some(
                "Esta biblioteca es de una versión más nueva de Quipboard. Puedes usarla, pero los \
                 cambios no se guardarán."
                    .into(),
            );
        }
        let ajustes = match leer(&carpeta.join("ajustes.json")) {
            Leido::Bien(a) => a,
            _ => Ajustes::default(),
        };
        let usos = match leer(&carpeta.join("usos.json")) {
            Leido::Bien(u) => u,
            _ => HashMap::new(),
        };
        Ok(Self { carpeta, datos, ajustes, aviso, solo_lectura, usos, usos_sin_guardar: false })
    }

    pub fn sonidos(&self) -> &[Sonido] {
        &self.datos.sonidos
    }

    pub fn categorias(&self) -> &[Categoria] {
        &self.datos.categorias
    }

    pub fn sonido(&self, id: Uuid) -> Res<&Sonido> {
        self.datos.sonidos.iter().find(|s| s.id == id).ok_or("Ese sonido ya no existe.".into())
    }

    pub fn usos(&self, id: Uuid) -> u32 {
        self.usos.get(&id).copied().unwrap_or(0)
    }

    pub fn contar_uso(&mut self, id: Uuid) {
        *self.usos.entry(id).or_default() += 1;
        self.usos_sin_guardar = true;
    }

    pub fn guardar_usos(&mut self) {
        if std::mem::take(&mut self.usos_sin_guardar) {
            // Si falla, se intenta de nuevo con el próximo sonido: no vale la pena avisar.
            let _ = guardar(&self.carpeta.join("usos.json"), &self.usos);
        }
    }

    pub fn atajos(&self) -> Vec<Atajo> {
        let a = &self.ajustes;
        let generales = [
            ("cortar", "Cortar todo", &a.atajo_cortar),
            ("guardar", "Guardar lo último", &a.atajo_guardar),
            ("rueda", "Rueda de sonidos", &a.atajo_rueda),
        ];
        generales
            .into_iter()
            .map(|(c, n, a)| (c.to_string(), n, a))
            .chain(self.sonidos().iter().map(|s| (s.id.to_string(), s.nombre.as_str(), &s.atajo)))
            .filter_map(|(clave, nombre, atajo)| {
                Some(Atajo { clave, nombre: nombre.into(), atajo: atajo.clone()? })
            })
            .collect()
    }

    pub fn ruta(&self, id: Uuid) -> PathBuf {
        self.carpeta.join("sonidos").join(format!("{id}.wav"))
    }

    /// Aplica un cambio solo si queda guardado: la memoria y el disco nunca difieren.
    fn cambiar(&mut self, f: impl FnOnce(&mut Datos) -> Res<()>) -> Res<()> {
        if self.solo_lectura {
            return Err("La biblioteca es de una versión más nueva; actualiza Quipboard.".into());
        }
        let mut nuevos = self.datos.clone();
        f(&mut nuevos)?;
        guardar(&self.carpeta.join("biblioteca.json"), &nuevos)?;
        self.datos = nuevos;
        Ok(())
    }

    pub fn guardar_ajustes(&self) -> Res<()> {
        guardar(&self.carpeta.join("ajustes.json"), &self.ajustes)
    }

    /// Registra un audio ya preparado con `preparar`.
    pub fn agregar(&mut self, nuevo: Preparado, categoria: Option<Uuid>) -> Res<Uuid> {
        self.insertar(nuevo, |d, s| {
            s.categoria = categoria.filter(|c| d.categorias.iter().any(|x| x.id == *c));
        })
    }

    /// Queda en una categoría con el nombre de su servidor; si no existe, se crea.
    pub fn agregar_de_discord(&mut self, nuevo: Preparado, origen: DeDiscord) -> Res<Uuid> {
        if self.sonidos().iter().any(|s| s.discord.as_ref() == Some(&origen.id)) {
            return Err("Ya lo tienes en Quipboard.".into());
        }
        let servidor = nombre_valido(&origen.servidor)?;
        self.insertar(nuevo, |d, s| {
            let existente = d.categorias.iter().find(|c| c.nombre == servidor).map(|c| c.id);
            s.categoria = existente.or_else(|| {
                let id = Uuid::new_v4();
                let icono = imagen_valida(origen.icono);
                d.categorias.push(Categoria { id, nombre: servidor, icono });
                Some(id)
            });
            s.emoji = emoji_valido(origen.emoji);
            s.discord = Some(origen.id);
        })
    }

    fn insertar(&mut self, nuevo: Preparado, completar: impl FnOnce(&mut Datos, &mut Sonido)) -> Res<Uuid> {
        let id = Uuid::new_v4();
        let ruta = self.ruta(id);
        let r = escribir_wav(&ruta, &nuevo.muestras).and_then(|()| {
            self.cambiar(|d| {
                let mut s = Sonido {
                    id,
                    nombre: nuevo.nombre,
                    color: REPARTO[d.sonidos.len() % REPARTO.len()],
                    categoria: None,
                    duracion_ms: (nuevo.muestras.len() / 2 * 1_000 / HZ) as u32,
                    volumen_db: 0.0,
                    ganancia_normalizacion_db: nuevo.ganancia_db,
                    normalizar: true,
                    al_repetir: Repetir::default(),
                    atajo: None,
                    emoji: None,
                    favorito: false,
                    discord: None,
                    recorte: None,
                    efectos: Efectos::default(),
                };
                completar(d, &mut s);
                d.sonidos.push(s);
                Ok(())
            })
        });
        if r.is_err() {
            let _ = fs::remove_file(ruta);
        }
        r.map(|()| id)
    }

    pub fn editar(&mut self, id: Uuid, c: Cambios) -> Res<()> {
        let nombre = nombre_valido(&c.nombre)?;
        let actual = self.sonido(id)?;
        let recorte = recorte_valido(c.recorte, actual.duracion_ms);
        // El volumen parejo se mide sobre lo que de verdad suena.
        let efectos = c.efectos.valido();
        let ganancia_db = if recorte == actual.recorte && efectos == actual.efectos {
            actual.ganancia_normalizacion_db
        } else {
            ganancia_de(&leer_sonido(&self.ruta(id), recorte, efectos)?).map_err(|e| e.to_string())?
        };
        self.cambiar(|d| {
            let categoria = c.categoria.filter(|c| d.categorias.iter().any(|x| x.id == *c));
            let s = d
                .sonidos
                .iter_mut()
                .find(|s| s.id == id)
                .ok_or("Ese sonido ya no existe.")?;
            s.nombre = nombre;
            s.color = c.color;
            s.categoria = categoria;
            s.volumen_db = if c.volumen_db.is_finite() { c.volumen_db.clamp(-30.0, 12.0) } else { 0.0 };
            s.normalizar = c.normalizar;
            s.al_repetir = c.al_repetir;
            s.atajo = c.atajo;
            s.emoji = emoji_valido(c.emoji);
            s.favorito = c.favorito;
            s.recorte = recorte;
            s.efectos = efectos;
            s.ganancia_normalizacion_db = ganancia_db;
            Ok(())
        })
    }

    /// Lo quita de la biblioteca y devuelve su archivo, con nombre reconocible, para la Papelera.
    pub fn quitar(&mut self, id: Uuid) -> Res<Option<PathBuf>> {
        let limpio: String = self
            .sonido(id)?
            .nombre
            .chars()
            .map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' })
            .collect();
        self.cambiar(|d| {
            d.sonidos.retain(|s| s.id != id);
            Ok(())
        })?;
        self.usos_sin_guardar |= self.usos.remove(&id).is_some();
        let original = self.ruta(id);
        let legible = original.with_file_name(format!("{limpio} ({id}).wav"));
        Ok(fs::rename(&original, &legible).is_ok().then_some(legible))
    }

    pub fn crear_categoria(&mut self, nombre: &str) -> Res<Categoria> {
        let nueva = Categoria { id: Uuid::new_v4(), nombre: nombre_valido(nombre)?, icono: None };
        self.cambiar(|d| {
            d.categorias.push(nueva.clone());
            Ok(())
        })?;
        Ok(nueva)
    }

    pub fn renombrar_categoria(&mut self, id: Uuid, nombre: &str) -> Res<Categoria> {
        let nombre = nombre_valido(nombre)?;
        let mut cambiada = None;
        self.cambiar(|d| {
            let c = d.categorias.iter_mut().find(|c| c.id == id).ok_or("Esa categoría ya no existe.")?;
            c.nombre = nombre;
            cambiada = Some(c.clone());
            Ok(())
        })?;
        cambiada.ok_or("Esa categoría ya no existe.".into())
    }

    /// Los sonidos de la categoría se conservan, sin categoría.
    pub fn quitar_categoria(&mut self, id: Uuid) -> Res<()> {
        self.cambiar(|d| {
            d.categorias.retain(|c| c.id != id);
            for s in d.sonidos.iter_mut().filter(|s| s.categoria == Some(id)) {
                s.categoria = None;
            }
            Ok(())
        })
    }
}

fn leer_wav(ruta: &Path) -> Res<Vec<i16>> {
    let hacer = || -> hound::Result<Vec<i16>> { hound::WavReader::open(ruta)?.samples().collect() };
    hacer().map_err(|_| "Falta el archivo de este sonido. Elimínalo y vuelve a agregarlo.".into())
}

/// `None` si abarca todo el sonido.
pub fn recorte_valido(r: Option<Recorte>, duracion_ms: u32) -> Option<Recorte> {
    let (desde, hasta) = r?;
    let desde = desde.min(duracion_ms.saturating_sub(RECORTE_MINIMO_MS));
    let hasta = hasta.clamp((desde + RECORTE_MINIMO_MS).min(duracion_ms), duracion_ms);
    (desde > 0 || hasta < duracion_ms).then_some((desde, hasta))
}

/// Lo que se oye: el trozo elegido, con sus efectos.
// shortcut: se calculan cada vez que se carga; 5 minutos de audio tardan unos 2 s. Guardarlos ya
// hechos si alguien usa efectos en audios largos.
pub fn leer_sonido(ruta: &Path, recorte: Option<Recorte>, efectos: Efectos) -> Res<Vec<i16>> {
    efectos.aplicar(recortar(leer_wav(ruta)?, recorte))
}

/// Suaviza los bordes para que el corte no haga clic.
fn recortar(mut muestras: Vec<i16>, recorte: Option<Recorte>) -> Vec<i16> {
    let Some((desde, hasta)) = recorte else { return muestras };
    let en = |ms: u32| ((ms as usize * HZ / 1_000) * 2).min(muestras.len());
    let (desde, hasta) = (en(desde), en(hasta));
    muestras.truncate(hasta);
    muestras.drain(..desde.min(hasta));
    let borde = (HZ / 200).min(muestras.len() / 4);
    for i in 0..borde {
        let g = i as f32 / borde as f32;
        let fin = muestras.len() - 1 - i * 2;
        for m in [i * 2, i * 2 + 1, fin, fin - 1] {
            muestras[m] = (f32::from(muestras[m]) * g) as i16;
        }
    }
    muestras
}

/// El pico de cada columna, de 0 a 255; el más alto del sonido llena el alto.
pub fn onda(ruta: &Path, columnas: usize) -> Res<Vec<u8>> {
    let muestras = leer_wav(ruta)?;
    let picos: Vec<u16> = (0..columnas)
        .map(|c| {
            let tramo = c * muestras.len() / columnas..(c + 1) * muestras.len() / columnas;
            muestras[tramo].iter().map(|m| m.unsigned_abs()).max().unwrap_or(0)
        })
        .collect();
    let mayor = u32::from(picos.iter().copied().max().unwrap_or(0).max(1));
    Ok(picos.into_iter().map(|p| (u32::from(p) * 255 / mayor) as u8).collect())
}

pub struct Preparado {
    nombre: String,
    muestras: Vec<i16>,
    ganancia_db: f32,
}

impl Preparado {
    pub fn new(nombre: &str, audio: Importado) -> Self {
        Self {
            nombre: nombre_valido(nombre).unwrap_or_else(|_| "Sin nombre".into()),
            muestras: audio.muestras,
            ganancia_db: audio.ganancia_db,
        }
    }
}

/// Decodifica un archivo del usuario. Es lento: se hace sin bloquear la biblioteca.
pub fn preparar(ruta: &Path) -> Res<Preparado> {
    let importado = con_cuidado(|| importar(ruta))?;
    let nombre = ruta.file_stem().map(|n| n.to_string_lossy().replace('_', " ")).unwrap_or_default();
    Ok(Preparado::new(&nombre, importado))
}

pub fn decodificar(datos: Vec<u8>) -> Res<Importado> {
    con_cuidado(|| importar_datos(datos))
}

/// Un archivo malicioso o roto puede hacer fallar al decodificador; no debe caer la app.
fn con_cuidado(f: impl FnOnce() -> motor::Res<Importado> + std::panic::UnwindSafe) -> Res<Importado> {
    std::panic::catch_unwind(|| f().map_err(|e| e.to_string())).map_err(|_| "El archivo está dañado.")?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Carpeta(PathBuf);

    impl Carpeta {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("quipboard-{}", Uuid::new_v4())))
        }
        fn abrir(&self) -> Biblioteca {
            Biblioteca::abrir(self.0.clone()).unwrap()
        }
        fn archivo(&self, n: &str) -> PathBuf {
            self.0.join(n)
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn audio(nombre: &str) -> Preparado {
        Preparado { nombre: nombre.into(), muestras: vec![100; HZ * 2], ganancia_db: -3.0 }
    }

    fn nombres(b: &Biblioteca) -> Vec<&str> {
        b.sonidos().iter().map(|s| s.nombre.as_str()).collect()
    }

    #[test]
    fn todo_sobrevive_a_un_cierre() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        let memes = b.crear_categoria("  Memes ").unwrap().id;
        b.agregar(audio("Bocina"), Some(memes)).unwrap();
        let id = b.sonidos()[0].id;
        let cambios = r#"{"nombre":"Corneta","color":"hielo","categoria":null,"volumen_db":99,
            "normalizar":false,"al_repetir":"detener","atajo":"Numpad1","emoji":" 📯 ","favorito":true}"#;
        b.editar(id, serde_json::from_str(cambios).unwrap()).unwrap();
        b.ajustes.volumen_mi = 0.25;
        b.ajustes.atajo_cortar = Some("F9".into());
        b.guardar_ajustes().unwrap();

        let b = c.abrir();
        let s = b.sonido(id).unwrap();
        assert_eq!((s.nombre.as_str(), s.color, s.volumen_db), ("Corneta", Color::Hielo, 12.0));
        assert_eq!((s.duracion_ms, s.al_repetir, s.categoria), (1_000, Repetir::Detener, None));
        assert_eq!((s.emoji.as_deref(), s.favorito), (Some("📯"), true));
        assert_eq!(b.categorias()[0].nombre, "Memes");
        assert_eq!(b.ajustes.volumen_mi, 0.25);
        assert_eq!(leer_wav(&b.ruta(id)).unwrap(), vec![100; HZ * 2]);
        assert!(b.aviso.is_none());
        let atajos: Vec<_> = b.atajos().into_iter().map(|a| (a.clave, a.atajo)).collect();
        assert_eq!(atajos, [("cortar".into(), "F9".into()), (id.to_string(), "Numpad1".into())]);
    }

    #[test]
    fn el_recorte_se_puede_deshacer() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        // Medio segundo casi mudo y medio segundo fuerte.
        let muestras: Vec<i16> = (0..HZ * 2)
            .map(|i| if i < HZ { 10 } else if i / 2 % 48 < 24 { 9_000 } else { -9_000 })
            .collect();
        let entero = ganancia_de(&muestras).unwrap();
        let id = b
            .agregar(Preparado { nombre: "Uno".into(), muestras, ganancia_db: entero }, None)
            .unwrap();
        assert_eq!(onda(&b.ruta(id), 2).unwrap(), [0, 255]);
        let editar = |b: &mut Biblioteca, recorte: &str| {
            let cambios = format!(
                r#"{{"nombre":"Uno","color":"hielo","categoria":null,"volumen_db":0,"normalizar":true,
                "al_repetir":"detener","atajo":null,"emoji":null,"recorte":{recorte}}}"#
            );
            b.editar(id, serde_json::from_str(&cambios).unwrap()).unwrap();
            b.sonido(id).unwrap().clone()
        };
        let s = editar(&mut b, "[500,750]");
        assert_eq!((s.recorte, s.suena_ms(), s.duracion_ms), (Some((500, 750)), 250, 1_000));
        let trozo = leer_sonido(&b.ruta(id), s.recorte, s.efectos).unwrap();
        assert_eq!(trozo.len(), HZ / 2);
        assert_eq!((trozo[0], trozo[trozo.len() - 1], trozo[HZ / 4].abs()), (0, 0, 9_000));

        // La parte casi muda necesita subir mucho más que el sonido entero.
        assert!(editar(&mut b, "[0,400]").ganancia_normalizacion_db > entero + 6.0);
        assert_eq!(editar(&mut b, "[990,20]").recorte, Some((900, 1_000)));
        assert_eq!(editar(&mut b, "[0,5000]").recorte, None);
        let s = editar(&mut b, "null");
        assert_eq!((s.suena_ms(), s.ganancia_normalizacion_db), (1_000, entero));
        assert_eq!(leer_sonido(&b.ruta(id), None, s.efectos).unwrap().len(), HZ * 2);
        // Más corto que el mínimo: no hay nada que recortar.
        assert_eq!(recorte_valido(Some((10, 20)), 50), None);
    }

    #[test]
    fn los_efectos_se_guardan_y_cambian_lo_que_dura() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        let muestras: Vec<i16> = (0..HZ * 2).map(|i| if i / 2 % 48 < 24 { 9_000 } else { -9_000 }).collect();
        let nuevo = Preparado { nombre: "Uno".into(), ganancia_db: ganancia_de(&muestras).unwrap(), muestras };
        let id = b.agregar(nuevo, None).unwrap();
        for (pedido, dura) in [
            (r#"{"tono":99,"velocidad":9}"#, 500),
            (r#"{"velocidad":0.5,"saturar":true}"#, 2_000),
            (r#"{"tono":-5,"eco":true}"#, 2_250),
            ("{}", 1_000),
        ] {
            let cambios = format!(
                r#"{{"nombre":"Uno","color":"hielo","categoria":null,"volumen_db":0,"normalizar":true,
                "al_repetir":"detener","atajo":null,"emoji":null,"efectos":{pedido}}}"#
            );
            b.editar(id, serde_json::from_str(&cambios).unwrap()).unwrap();
            let s = c.abrir().sonido(id).unwrap().clone();
            assert!((-12..=12).contains(&s.efectos.tono));
            let suena = leer_sonido(&b.ruta(id), s.recorte, s.efectos).unwrap();
            assert_eq!(s.suena_ms(), dura, "{pedido}");
            assert!((suena.len() as i64 / 96 - i64::from(dura)).abs() < 40, "{pedido}: {}", suena.len() / 96);
            // El volumen parejo se mide con el efecto puesto.
            assert_eq!(s.ganancia_normalizacion_db, ganancia_de(&suena).unwrap());
        }
    }

    #[test]
    fn los_usos_sobreviven_y_no_tocan_la_biblioteca() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        let [uno, dos] = ["Uno", "Dos"].map(|n| b.agregar(audio(n), None).unwrap());
        let antes = fs::read(c.archivo("biblioteca.json")).unwrap();
        for id in [uno, dos, uno] {
            b.contar_uso(id);
        }
        b.guardar_usos();
        assert_eq!(fs::read(c.archivo("biblioteca.json")).unwrap(), antes);
        let mut b = c.abrir();
        assert_eq!((b.usos(uno), b.usos(dos)), (2, 1));
        b.quitar(uno).unwrap();
        b.guardar_usos();
        assert_eq!(c.abrir().usos(uno), 0);
        fs::write(c.archivo("usos.json"), "roto").unwrap();
        let b = c.abrir();
        assert!(b.aviso.is_none() && b.usos(dos) == 0);
    }

    #[test]
    fn abre_una_biblioteca_anterior() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        b.crear_categoria("Memes").unwrap();
        b.agregar(audio("Uno"), None).unwrap();
        let ruta = c.archivo("biblioteca.json");
        let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&ruta).unwrap()).unwrap();
        for campo in ["atajo", "emoji", "favorito", "discord", "recorte", "efectos"] {
            v["sonidos"][0].as_object_mut().unwrap().remove(campo).unwrap();
        }
        v["categorias"][0].as_object_mut().unwrap().remove("icono").unwrap();
        fs::write(&ruta, v.to_string()).unwrap();
        let b = c.abrir();
        assert_eq!(nombres(&b), ["Uno"]);
        assert!(b.aviso.is_none() && b.atajos().is_empty());
    }

    #[test]
    fn lo_de_discord_se_agrupa_por_servidor_y_no_se_repite() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        let origen = |id: &str, emoji: &str| DeDiscord {
            id: id.into(),
            nombre: String::new(),
            emoji: Some(emoji.into()),
            servidor: "Mi servidor".into(),
            icono: Some("https://ejemplo.com/rastreador.png".into()),
        };
        b.agregar_de_discord(audio("Uno"), origen("1", "data:image/webp;base64,AA")).unwrap();
        b.agregar_de_discord(audio("Dos"), origen("2", "data:text/html,malo")).unwrap();
        assert!(b.agregar_de_discord(audio("Uno"), origen("1", "🎺")).is_err());
        let b = c.abrir();
        assert_eq!(nombres(&b), ["Uno", "Dos"]);
        assert_eq!(b.categorias().len(), 1);
        // Solo se aceptan imágenes incluidas, nunca direcciones de internet.
        assert_eq!(b.categorias()[0].icono, None);
        assert!(b.sonidos().iter().all(|s| s.categoria == Some(b.categorias()[0].id)));
        assert!(b.sonidos()[0].emoji.is_some() && b.sonidos()[1].emoji.is_none());
    }

    #[test]
    fn una_biblioteca_danada_recupera_la_copia() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        b.agregar(audio("Uno"), None).unwrap();
        b.agregar(audio("Dos"), None).unwrap();
        fs::write(c.archivo("biblioteca.json"), "{ a medias").unwrap();
        let b = c.abrir();
        assert_eq!(nombres(&b), ["Uno"]);
        assert!(b.aviso.is_some());
    }

    #[test]
    fn cierre_entre_los_dos_renombrados() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        b.agregar(audio("Uno"), None).unwrap();
        fs::rename(c.archivo("biblioteca.json"), c.archivo("biblioteca.bak.json")).unwrap();
        assert_eq!(nombres(&c.abrir()), ["Uno"]);
    }

    #[test]
    fn si_no_hay_rescate_no_se_pisa_lo_danado() {
        let c = Carpeta::new();
        c.abrir();
        fs::write(c.archivo("biblioteca.json"), "roto").unwrap();
        let mut b = c.abrir();
        assert!(b.sonidos().is_empty() && b.aviso.is_some());
        b.agregar(audio("Nuevo"), None).unwrap();
        let apartadas = fs::read_dir(&c.0)
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().starts_with("biblioteca.danada"))
            .filter(|f| fs::read_to_string(f.path()).unwrap() == "roto");
        assert_eq!(apartadas.count(), 1);
    }

    #[test]
    fn una_version_futura_no_se_toca() {
        let c = Carpeta::new();
        c.abrir();
        let futura = r#"{"version":2,"categorias":[],"sonidos":[],"algo_nuevo":1}"#;
        fs::write(c.archivo("biblioteca.json"), futura).unwrap();
        let mut b = c.abrir();
        assert!(b.agregar(audio("Uno"), None).is_err());
        assert_eq!(fs::read_to_string(c.archivo("biblioteca.json")).unwrap(), futura);
        assert_eq!(fs::read_dir(c.archivo("sonidos")).unwrap().count(), 0);
    }

    #[test]
    fn quitar_un_sonido_y_una_categoria() {
        let c = Carpeta::new();
        let mut b = c.abrir();
        let cat = b.crear_categoria("Memes").unwrap().id;
        b.agregar(audio("¿Qué? a/b"), Some(cat)).unwrap();
        b.agregar(audio("Otro"), Some(cat)).unwrap();
        b.quitar_categoria(cat).unwrap();
        assert!(b.sonidos().iter().all(|s| s.categoria.is_none()));
        let archivo = b.quitar(b.sonidos()[0].id).unwrap().unwrap();
        assert!(archivo.file_name().unwrap().to_string_lossy().starts_with("_Qué_ a_b ("));
        assert_eq!(nombres(&c.abrir()), ["Otro"]);
        assert!(b.crear_categoria("   ").is_err());
    }
}
