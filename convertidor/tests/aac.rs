//! Importa AAC (M4A) a `.mmpt2` y lo exporta de vuelta a MP3.
//! El M4A de prueba lo genera ffmpeg (oráculo de prueba, regla 5); si no está, la prueba se omite.

use std::{fs, path::PathBuf, process::Command};

fn dir_temporal() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("convertidor-aac-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ffmpeg_disponible() -> bool {
    Command::new("ffmpeg").arg("-version").output().map(|o| o.status.success()).unwrap_or(false)
}

#[test]
fn importa_aac_a_mmpt2_y_exporta_a_mp3() {
    if !ffmpeg_disponible() {
        eprintln!("ffmpeg no está; se omite la prueba de AAC");
        return;
    }
    let dir = dir_temporal();
    let m4a = dir.join("tono.m4a");
    let mmpt = dir.join("tono.mmpt2");
    let mp3 = dir.join("tono.mp3");

    let ok = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=2:sample_rate=44100", "-ac", "2", "-c:a", "aac", "-b:a", "128k"])
        .arg(&m4a)
        .status()
        .unwrap()
        .success();
    assert!(ok, "ffmpeg no pudo generar el M4A de prueba");

    let estado = Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg("aac")
        .arg(&m4a)
        .arg(&mmpt)
        .status()
        .unwrap();
    assert!(estado.success(), "importar AAC falló");

    let bytes = fs::read(&mmpt).unwrap();
    let c = mmpt_core::v2::Mmpt2::open(&bytes).expect("la salida debe ser MMPT v2 válido");
    assert!(c.is_playable());
    let pcm = mmpt_core::gosbi::decode(c.block(*b"AUDF").unwrap().payload).unwrap();
    assert_eq!(pcm.sample_rate, 44_100);
    assert_eq!(pcm.channels, 2);
    assert_eq!(pcm.bits, 24);
    // Dos segundos, con una tolerancia de 50 ms por el retardo del codificador (sin gapless).
    let frames = pcm.samples.len() / 2;
    assert!((frames as i64 - 88_200).abs() < 2205, "duración: {frames} frames");
    // No puede ser silencio.
    let energia: f64 = pcm.samples.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / pcm.samples.len() as f64;
    assert!(energia.sqrt() > 1.0e5, "el audio importado está casi en silencio");

    let estado = Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg("mp3")
        .arg(&mmpt)
        .arg(&mp3)
        .status()
        .unwrap();
    assert!(estado.success(), "exportar a MP3 falló");
    let head = fs::read(&mp3).unwrap();
    assert_eq!(head[0], 0xFF);
    assert_eq!(head[1] & 0xE0, 0xE0);
}

#[test]
fn rechaza_archivo_que_no_es_aac() {
    let dir = dir_temporal();
    let falso = dir.join("falso.m4a");
    fs::write(&falso, b"esto no es un contenedor").unwrap();
    let salida = dir.join("nada.mmpt2");
    let estado = Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg("aac")
        .arg(&falso)
        .arg(&salida)
        .status()
        .unwrap();
    assert!(!estado.success());
    assert!(!salida.exists());
}
