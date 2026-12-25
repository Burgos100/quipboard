//! Un servidor web mínimo para usar el celular de mando por la red de la casa. Solo entiende pedidos
//! sin cuerpo; quién puede pedir qué se decide en `main.rs`.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use uuid::Uuid;

/// Fijo, para que el enlace guardado en el celular siga sirviendo.
pub const PUERTO: u16 = 48_770;
const PACIENCIA: Duration = Duration::from_secs(5);
const MAX_PEDIDO: usize = 8 * 1024;
const MAX_CONEXIONES: usize = 32;

/// Las copias de prueba no se abren a la red: así Windows no pregunta por el firewall.
const SOLO_ESTE_PC: bool = cfg!(debug_assertions);

pub struct Pedido {
    pub metodo: String,
    pub ruta: String,
    /// Va en una cabecera propia: otra página web no puede enviarla sin permiso de este servidor.
    pub clave: Option<Uuid>,
}

pub struct Respuesta {
    pub codigo: u16,
    pub tipo: String,
    pub cuerpo: Vec<u8>,
}

impl Respuesta {
    pub fn texto(codigo: u16, texto: impl Into<String>) -> Self {
        Self { codigo, tipo: "text/plain; charset=utf-8".into(), cuerpo: texto.into().into_bytes() }
    }
}

/// Deja de atender al soltarlo.
pub struct Servidor {
    parar: Arc<AtomicBool>,
    donde: SocketAddr,
    hilo: Option<JoinHandle<()>>,
}

impl Servidor {
    pub fn new(puerto: u16, atender: impl Fn(&Pedido) -> Respuesta + Send + Sync + 'static) -> std::io::Result<Self> {
        let ip = if SOLO_ESTE_PC { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let oido = TcpListener::bind((ip, puerto))?;
        let donde = SocketAddr::from((Ipv4Addr::LOCALHOST, oido.local_addr()?.port()));
        let parar = Arc::new(AtomicBool::new(false));
        let fin = parar.clone();
        let hilo = thread::Builder::new().name("celular".into()).spawn(move || {
            let atender = Arc::new(atender);
            // Cada conexión guarda una copia mientras vive.
            let vivas = Arc::new(());
            while !fin.load(Relaxed) {
                let Ok((conexion, quien)) = oido.accept() else {
                    thread::sleep(Duration::from_millis(100));
                    continue;
                };
                if !es_de_casa(quien.ip()) || Arc::strong_count(&vivas) > MAX_CONEXIONES {
                    continue;
                }
                let (atender, viva) = (atender.clone(), vivas.clone());
                let _ = thread::Builder::new().spawn(move || {
                    let _viva = viva;
                    let _ = responder(conexion, &*atender);
                });
            }
        })?;
        Ok(Self { parar, donde, hilo: Some(hilo) })
    }
}

impl Drop for Servidor {
    fn drop(&mut self) {
        self.parar.store(true, Relaxed);
        // Despierta a `accept`.
        let _ = TcpStream::connect_timeout(&self.donde, Duration::from_secs(1));
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

fn es_de_casa(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() || ip.is_loopback())
}

/// Dónde encuentra el celular a este PC. No envía nada: solo pregunta a Windows qué red usaría.
// shortcut: con una VPN puede salir su dirección; dejar elegir la red si a alguien le pasa.
pub fn direccion() -> Option<String> {
    let ip = if SOLO_ESTE_PC {
        Ipv4Addr::LOCALHOST.into()
    } else {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect("192.0.2.1:9").ok()?;
        s.local_addr().ok()?.ip()
    };
    Some(format!("{ip}:{PUERTO}"))
}

fn responder(mut conexion: TcpStream, atender: &dyn Fn(&Pedido) -> Respuesta) -> std::io::Result<()> {
    conexion.set_write_timeout(Some(PACIENCIA))?;
    let Some(cabecera) = leer(&mut conexion) else { return Ok(()) };
    let r = match entender(&cabecera) {
        Some(p) => atender(&p),
        None => Respuesta::texto(400, "Pedido no válido."),
    };
    let mut salida = format!(
        "HTTP/1.1 {} -\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'self'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; font-src 'self' data:; frame-ancestors 'none'\r\n\r\n",
        r.codigo,
        r.tipo,
        r.cuerpo.len(),
    )
    .into_bytes();
    salida.extend(r.cuerpo);
    conexion.write_all(&salida)
}

/// Hasta la línea en blanco. `None` si tarda demasiado, es muy largo o se corta.
fn leer(conexion: &mut TcpStream) -> Option<String> {
    let limite = Instant::now() + PACIENCIA;
    let mut datos = Vec::new();
    let mut trozo = [0; 1024];
    while !datos.windows(4).any(|v| v == b"\r\n\r\n") {
        let queda = limite.checked_duration_since(Instant::now()).filter(|d| !d.is_zero())?;
        conexion.set_read_timeout(Some(queda)).ok()?;
        let n = conexion.read(&mut trozo).ok()?;
        if n == 0 || datos.len() + n > MAX_PEDIDO {
            return None;
        }
        datos.extend(&trozo[..n]);
    }
    String::from_utf8(datos).ok()
}

fn entender(cabecera: &str) -> Option<Pedido> {
    let mut lineas = cabecera.split("\r\n");
    let mut primera = lineas.next()?.split(' ');
    let (metodo, ruta) = (primera.next()?, primera.next()?);
    if !primera.next()?.starts_with("HTTP/1.") || !ruta.starts_with('/') {
        return None;
    }
    let clave = lineas
        .filter_map(|l| l.split_once(':'))
        .find(|(n, _)| n.eq_ignore_ascii_case("x-quipboard"))
        .and_then(|(_, v)| v.trim().parse().ok());
    Some(Pedido { metodo: metodo.into(), ruta: ruta.split('?').next()?.into(), clave })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pedir(donde: SocketAddr, texto: &str) -> String {
        let mut c = TcpStream::connect(donde).unwrap();
        c.set_read_timeout(Some(PACIENCIA * 2)).unwrap();
        c.write_all(texto.as_bytes()).unwrap();
        let mut r = String::new();
        let _ = c.read_to_string(&mut r);
        r
    }

    #[test]
    fn atiende_y_se_apaga() {
        let clave = Uuid::new_v4();
        let s = Servidor::new(0, move |p| {
            let codigo = if p.clave == Some(clave) { 200 } else { 401 };
            Respuesta::texto(codigo, format!("{} {}", p.metodo, p.ruta))
        })
        .unwrap();
        let donde = s.donde;
        // Conexiones abiertas sin pedir nada, como hacen los navegadores, no estorban.
        let _mudas: Vec<_> = (0..5).map(|_| TcpStream::connect(donde).unwrap()).collect();

        let bien = pedir(donde, &format!("POST /api/x?y=1 HTTP/1.1\r\nx-QUIPBOARD: {clave}\r\n\r\n"));
        assert!(bien.starts_with("HTTP/1.1 200 ") && bien.ends_with("\r\n\r\nPOST /api/x"), "{bien}");
        for mala in ["", "x-quipboard: \r\n", "x-quipboard: hola\r\n", "otra: 1\r\n"] {
            assert!(pedir(donde, &format!("GET / HTTP/1.1\r\n{mala}\r\n")).starts_with("HTTP/1.1 401 "));
        }
        assert!(pedir(donde, "hola\r\n\r\n").starts_with("HTTP/1.1 400 "));
        assert_eq!(pedir(donde, &format!("GET /{} HTTP/1.1\r\n", "a".repeat(MAX_PEDIDO))), "");

        drop(s);
        assert!(TcpStream::connect_timeout(&donde, Duration::from_millis(300)).is_err());
    }

    #[test]
    fn solo_la_red_de_la_casa() {
        for (ip, si) in [("192.168.1.20", true), ("10.0.0.5", true), ("172.20.1.1", true), ("127.0.0.1", true),
            ("8.8.8.8", false), ("172.40.0.1", false), ("::1", false)]
        {
            assert_eq!(es_de_casa(ip.parse().unwrap()), si, "{ip}");
        }
    }
}
