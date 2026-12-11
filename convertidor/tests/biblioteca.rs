//! La API de biblioteca (`convertidor::a_mmpt2`) que usa Stone: formato reconocido por contenido,
//! basura y truncados sin pánico, y MP3/Ogg generados con ffmpeg (oráculo de prueba, regla 5).

use std::{fs, path::PathBuf, process::Command};

fn fixture(carpeta: &str, nombre: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(carpeta).join(nombre)
}

fn ffmpeg_disponible() -> bool {
    Command::new("ffmpeg").arg("-version").output().map(|o| o.status.success()).unwrap_or(false)
}

fn audio_de(mmpt2: &[u8]) -> (u32, u8, usize) {
    let c = mmpt_core::v2::Mmpt2::open(mmpt2).expect("MMPT v2 válido");
    let pcm = mmpt_core::gosbi::decode(c.block(*b"AUDF").unwrap().payload).unwrap();
    (pcm.sample_rate, pcm.channels, pcm.samples.len() / usize::from(pcm.channels))
}

#[test]
fn wav_por_contenido_sin_extension_correcta() {
    let datos = fs::read(fixture("wav", "ref_s16.wav")).unwrap();
    let salida = convertidor::a_mmpt2(&datos, "", "prueba").unwrap();
    let (tasa, canales, tramas) = audio_de(&salida);
    assert!(tasa > 0 && canales > 0 && tramas > 0);
}

#[test]
fn flac_por_contenido() {
    let datos = fs::read(fixture("flac", "st16.flac")).unwrap();
    assert!(convertidor::a_mmpt2(&datos, "flac", "x").is_ok());
}

#[test]
fn mp3_y_ogg_coinciden_con_la_duracion_de_ffmpeg() {
    if !ffmpeg_disponible() {
        eprintln!("ffmpeg no está; se omite");
        return;
    }
    let dir = std::env::temp_dir().join(format!("convertidor-bib-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (codec, extra, ext) in [("libmp3lame", "192k", "mp3"), ("libvorbis", "5", "ogg")] {
        let fuente = dir.join(format!("tono.{ext}"));
        let args: Vec<&str> = if ext == "mp3" { vec!["-b:a", extra] } else { vec!["-q:a", extra] };
        let ok = Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=2:sample_rate=44100", "-ac", "2", "-c:a", codec])
            .args(&args)
            .arg(&fuente)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let datos = fs::read(&fuente).unwrap();
        let salida = convertidor::a_mmpt2(&datos, ext, "tono").unwrap();
        let (tasa, canales, tramas) = audio_de(&salida);
        assert_eq!((tasa, canales), (44_100, 2));
        assert!((tramas as i64 - 88_200).abs() < 2205, "{ext}: {tramas} tramas");
    }
}

#[test]
fn basura_y_truncados_son_error_no_panic() {
    assert!(convertidor::a_mmpt2(b"", "mp3", "x").is_err());
    assert!(convertidor::a_mmpt2(b"esto no es audio", "", "x").is_err());
    let datos = fs::read(fixture("wav", "ref_s16.wav")).unwrap();
    for n in (0..datos.len()).step_by(997) {
        let _ = convertidor::a_mmpt2(&datos[..n], "wav", "x");
    }
    let mut alterado = datos.clone();
    for i in (40..alterado.len()).step_by(211) {
        alterado[i] ^= 0x5A;
    }
    let _ = convertidor::a_mmpt2(&alterado, "", "x");
}
