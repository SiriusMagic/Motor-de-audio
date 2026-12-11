//! Prueba de punta a punta: un contenedor MMPT con audio se exporta a MP3 válido.
//! ffprobe solo se usa aquí, como oráculo de prueba (regla 5 del repo).

use std::{fs, process::Command};

use mmpt_core::container::{self, Container, KIND_AUDIO};
use mmpt_core::gosbi::Pcm;

fn tono(rate: u32, channels: u8, segundos: u32) -> Pcm {
    let frames = rate * segundos;
    let mut samples = Vec::with_capacity((frames * channels as u32) as usize);
    for n in 0..frames {
        let v = ((n as f64 * 440.0 * std::f64::consts::TAU / rate as f64).sin() * 12000.0) as i32;
        for _ in 0..channels {
            samples.push(v);
        }
    }
    Pcm { sample_rate: rate, channels, bits: 16, samples }
}

fn temp(nombre: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("convertidor-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir.join(nombre)
}

#[test]
fn exporta_estereo_a_mp3() {
    let pcm = tono(44_100, 2, 2);
    let track = container::audio_track(&pcm).unwrap();
    let bytes = container::write(&[track]).unwrap();
    let entrada = temp("entrada.mmpt");
    let salida = temp("salida.mp3");
    fs::write(&entrada, &bytes).unwrap();

    let estado = Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg("mp3")
        .arg(&entrada)
        .arg(&salida)
        .arg("192")
        .status()
        .unwrap();
    assert!(estado.success());

    let mp3 = fs::read(&salida).unwrap();
    // Un fotograma MPEG-1 Capa III empieza por 0xFFE (sincronía).
    assert!(mp3.len() > 1000, "salida demasiado pequeña: {} bytes", mp3.len());
    assert_eq!(mp3[0], 0xFF);
    assert_eq!(mp3[1] & 0xE0, 0xE0);

    if let Ok(out) = Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "stream=codec_name,channels,sample_rate", "-of", "csv=p=0"])
        .arg(&salida)
        .output()
    {
        let texto = String::from_utf8_lossy(&out.stdout);
        assert!(texto.contains("mp3"), "ffprobe no ve MP3: {texto}");
        assert!(texto.contains("44100"), "frecuencia: {texto}");
    }
    let c = Container::open(&bytes).unwrap();
    assert!(c.tracks().iter().any(|t| t.kind == KIND_AUDIO));
}

#[test]
fn rechaza_entrada_mala_sin_panic() {
    let entrada = temp("basura.mmpt");
    fs::write(&entrada, b"no es un contenedor").unwrap();
    let salida = temp("nada.mp3");
    let estado = Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg("mp3")
        .arg(&entrada)
        .arg(&salida)
        .status()
        .unwrap();
    assert!(!estado.success());
    assert!(!salida.exists());
}
