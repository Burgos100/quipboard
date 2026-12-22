//! Fase 0 de Quipboard: demostrar lo difícil antes de hacer la app. Ver PLAN.md, sección 14.

mod anillo;
mod audio;
mod autoprueba;
mod teclas;

use std::io::{BufRead, stdin};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use audio::*;
use wasapi::{Direction, initialize_mta};

const AYUDA: &str = "Uso:
  fase0 dispositivos                 lista micrófonos y salidas
  fase0 mezcla [sonido.wav] [mic]    tu voz + un sonido hacia el cable
  fase0 captura                      guarda los últimos 10 s del PC
  fase0 atajos                       prueba las teclas dentro de un juego
  fase0 autoprueba [segundos] [mic]  comprueba todo sin ayuda de nadie
[mic] es parte del nombre del micrófono, por ejemplo: usb";

const SONIDO: &str = r"C:\Windows\Media\tada.wav";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let r = match arg(0) {
        Some("dispositivos") => dispositivos(),
        Some("mezcla") => mezcla(arg(1).unwrap_or(SONIDO), arg(2)),
        Some("captura") => captura(),
        Some("atajos") => atajos(),
        Some("autoprueba") => segundos(arg(1)).and_then(|s| {
            initialize_mta().ok()?;
            autoprueba::ejecutar(s, arg(2))
        }),
        // Lo usa la autoprueba como "otro programa que suena"; va al cable, no a los auriculares.
        Some("tono") => segundos(arg(1)).and_then(tono_ajeno),
        _ => {
            println!("{AYUDA}");
            Ok(())
        }
    };
    if let Err(e) = r {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn segundos(texto: Option<&str>) -> Res<usize> {
    match texto.unwrap_or("10").parse() {
        Ok(s @ 1..=3600) => Ok(s),
        _ => Err("los segundos deben ser un número entre 1 y 3600".into()),
    }
}

fn dispositivos() -> Res<()> {
    initialize_mta().ok()?;
    for (titulo, dir) in [("Micrófonos", Direction::Capture), ("Salidas", Direction::Render)] {
        let actual = predeterminado(dir).map(|d| d.id).unwrap_or_default();
        println!("{titulo}:");
        for d in listar(dir)? {
            println!("  {} {}", if d.id == actual { "*" } else { " " }, d.nombre);
        }
    }
    println!("* = predeterminado de Windows");
    Ok(())
}

/// Un hilo de audio que falla lo dice y termina el programa: seguir a medias engañaría la prueba.
fn hilo(nombre: &'static str, f: impl FnOnce() -> Res<()> + Send + 'static) {
    thread::spawn(move || {
        if let Err(e) = f() {
            eprintln!("Error en {nombre}: {e}");
            std::process::exit(1);
        }
    });
}

fn mezcla(ruta: &str, filtro_mic: Option<&str>) -> Res<()> {
    initialize_mta().ok()?;
    let mic = real(Direction::Capture, filtro_mic)?;
    let auriculares = real(Direction::Render, None)?;
    let entrada = cable(Direction::Render)?;
    let sonido = Arc::new(cargar_wav(ruta)?);
    println!("Micrófono:  {}", mic.nombre);
    println!("Auriculares: {}", auriculares.nombre);
    println!("Sonido:     {ruta} ({:.1} s)", sonido.len() as f32 / 2.0 / HZ as f32);

    let control = Arc::new(Control::default());
    let salud = Arc::new(Salud::default());
    let (mut tx, rx) = cola_microfono();
    let lector = Microfono::new(rx, salud.clone())?;

    let (c, s) = (control.clone(), salud.clone());
    hilo("el micrófono", move || {
        capturar(|| cliente_de(&mic.id), &c.salir, |m, _| encolar(&mut tx, m, &s))
    });
    let (c, w) = (control.clone(), sonido.clone());
    hilo("el cable", move || reproducir(&entrada.id, &w, 0.7, Some(lector), &c));
    let (c, w) = (control.clone(), sonido.clone());
    hilo("los auriculares", move || reproducir(&auriculares.id, &w, 0.4, None, &c));

    let c = control.clone();
    thread::spawn(move || {
        teclas::escuchar(&[teclas::SONAR, teclas::CORTAR], |t| {
            let orden = if t.nombre == teclas::SONAR.nombre { &c.disparo } else { &c.corte };
            orden.fetch_add(1, Relaxed);
        })
    });

    let s = salud.clone();
    thread::spawn(move || {
        loop {
            thread::sleep(Duration::from_secs(30));
            println!(
                "  voz: {} cortes, {} descartes, cola {:.1} ms, corrección {} ppm",
                s.cortes.load(Relaxed),
                s.descartes.load(Relaxed),
                s.cola_frames.load(Relaxed) as f32 / 48.0,
                s.deriva_ppm.load(Relaxed),
            );
        }
    });

    println!("\nEn Discord elige \"CABLE Output\" como micrófono.");
    println!("Enter o Num1: sonar | c o Num0: cortar | q: salir\n");
    for linea in stdin().lock().lines() {
        match linea?.trim() {
            "" => control.disparo.fetch_add(1, Relaxed),
            "c" => control.corte.fetch_add(1, Relaxed),
            "q" => break,
            _ => 0,
        };
    }
    control.salir.store(true, Relaxed);
    thread::sleep(Duration::from_millis(100));
    Ok(())
}

fn captura() -> Res<()> {
    let anillo = Arc::new(Mutex::new(anillo::Anillo::new()));
    let control = Arc::new(Control::default());
    let (a, c) = (anillo.clone(), control.clone());
    hilo("la captura", move || {
        capturar(cliente_loopback, &c.salir, |m, t| a.lock().unwrap().escribir(m, t))
    });
    println!("Escuchando el PC, solo en memoria. Enter: guardar los últimos 10 s | q: salir");
    for linea in stdin().lock().lines() {
        if linea?.trim() == "q" {
            break;
        }
        let datos = anillo.lock().unwrap().copiar(ahora());
        if datos.iter().all(|m| *m == 0.0) {
            println!("No ha sonado nada; no guardo.");
            continue;
        }
        std::fs::create_dir_all("capturas")?;
        let ruta = format!("capturas/captura-{}.wav", ahora() / 10_000);
        let spec = hound::WavSpec {
            channels: 2,
            sample_rate: HZ as u32,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut wav = hound::WavWriter::create(&ruta, spec)?;
        for m in &datos {
            wav.write_sample((m.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
        }
        wav.finalize()?;
        println!("Guardado: {ruta} ({:.1} s)", datos.len() as f32 / 2.0 / HZ as f32);
    }
    Ok(())
}

fn atajos() -> Res<()> {
    use teclas::*;
    println!("Entra al juego y pulsa cada tecla, también manteniendo Shift. Ctrl+C: salir");
    escuchar(&[SONAR, CORTAR, CTRL_ALT_1, F8, SHIFT_F8, F13], |t| {
        println!("{} pulsada", t.nombre);
        println!("{} soltada tras {} ms", t.nombre, t.esperar_soltar());
    });
    Ok(())
}

fn tono_ajeno(segundos: usize) -> Res<()> {
    initialize_mta().ok()?;
    let id = cable(Direction::Render)?.id;
    let sonido = autoprueba::tono(autoprueba::AJENO, segundos);
    let control = Arc::new(Control::default());
    let c = control.clone();
    hilo("el tono", move || reproducir(&id, &sonido, 1.0, None, &c));
    thread::sleep(Duration::from_millis(300));
    control.disparo.fetch_add(1, Relaxed);
    thread::sleep(Duration::from_secs(segundos as u64));
    Ok(())
}
