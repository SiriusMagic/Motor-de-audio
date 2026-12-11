//! Importación de WAV y FLAC a `.mmpt2`, comprobada contra referencias exactas (fixtures generados
//! con ffmpeg). La sonoridad se compara con el filtro `ebur128` de ffmpeg, solo como oráculo.

use std::{fs, path::{Path, PathBuf}, process::Command};

use mmpt_core::gosbi::{self, Pcm};
use mmpt_core::meta::{hash, loud, orig, seek::SeekTable, trak::Trak};
use mmpt_core::v2::{self, Mmpt2};

fn fixtures(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(rel)
}

fn temp(nombre: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("convertidor-importa-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir.join(nombre)
}

fn importa(formato: &str, entrada: &Path, salida: &Path) {
    let estado = Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg(formato)
        .arg(entrada)
        .arg(salida)
        .status()
        .unwrap();
    assert!(estado.success(), "importar {formato} falló");
}

/// Muestras esperadas a partir de un PCM crudo little endian (como en los fixtures).
fn desde_raw(raw: &[u8], bits: u8) -> Vec<i32> {
    let n = (bits as usize).div_ceil(8);
    raw.chunks_exact(n)
        .map(|s| match bits {
            16 => i32::from(i16::from_le_bytes([s[0], s[1]])),
            24 => (i32::from(s[2] as i8) << 16) | (i32::from(s[1]) << 8) | i32::from(s[0]),
            _ => unreachable!(),
        })
        .collect()
}

fn audio_de(mmpt: &[u8]) -> Pcm {
    let c = Mmpt2::open(mmpt).expect("MMPT v2 válido");
    assert!(c.is_playable());
    gosbi::decode(c.block(*b"AUDF").unwrap().payload).unwrap()
}

#[test]
fn wav_s16_es_identico_bit_a_bit() {
    let entrada = fixtures("wav/ref_s16.wav");
    let salida = temp("s16.mmpt2");
    importa("wav", &entrada, &salida);
    let mmpt = fs::read(&salida).unwrap();
    let pcm = audio_de(&mmpt);
    let raw = fs::read(fixtures("wav/ref_s16.raw")).unwrap();
    assert_eq!((pcm.sample_rate, pcm.channels, pcm.bits), (48_000, 2, 16));
    assert_eq!(pcm.samples, desde_raw(&raw, 16));
}

#[test]
fn flac_st16_y_st24_son_identicos_bit_a_bit() {
    for (nombre, bits, raw_nombre) in [("st16", 16u8, "st16.raw"), ("st24", 24u8, "st24.raw")] {
        let salida = temp(&format!("{nombre}.mmpt2"));
        importa("flac", &fixtures(&format!("flac/{nombre}.flac")), &salida);
        let pcm = audio_de(&fs::read(&salida).unwrap());
        let raw = fs::read(fixtures(&format!("flac/{raw_nombre}"))).unwrap();
        assert_eq!(pcm.bits, bits, "{nombre}");
        assert_eq!(pcm.samples, desde_raw(&raw, bits), "{nombre}");
    }
}

#[test]
fn bloques_del_motor_estan_y_son_coherentes() {
    let entrada = fixtures("wav/ref_s16.wav");
    let salida = temp("bloques.mmpt2");
    importa("wav", &entrada, &salida);
    let mmpt = fs::read(&salida).unwrap();
    let c = Mmpt2::open(&mmpt).unwrap();
    for ty in [b"HEAD", b"TRAK", b"AUDF", b"LOUD", b"HASH", b"SEEK", b"ORIG"] {
        assert!(c.block(*ty).is_some(), "falta {}", String::from_utf8_lossy(ty));
    }
    let pcm = audio_de(&mmpt);
    let trak = Trak::decode(c.block(*b"TRAK").unwrap().payload).unwrap();
    assert_eq!(trak.sample_rate, pcm.sample_rate);
    let h = hash::decode(c.block(*b"HASH").unwrap().payload).unwrap();
    assert_eq!(h, hash::pcm_md5(&pcm));
    let s = SeekTable::decode(c.block(*b"SEEK").unwrap().payload).unwrap();
    assert_eq!(s.points[0], (0, 0));
    assert_eq!(orig::decode(c.block(*b"ORIG").unwrap().payload).unwrap(), "WAV (PCM), sin pérdida");
    let l = loud::Loudness::decode(c.block(*b"LOUD").unwrap().payload).unwrap();
    assert!(l.integrated_lufs.is_finite());
}

/// Lee «I: … LUFS» del resumen que imprime el filtro ebur128 de ffmpeg (oráculo de prueba).
fn lufs_de_ffmpeg(wav: &Path) -> Option<f64> {
    let out = Command::new("ffmpeg")
        .args(["-hide_banner", "-nostats", "-i"])
        .arg(wav)
        .args(["-af", "ebur128=peak=sample", "-f", "null", "-"])
        .output()
        .ok()?;
    let texto = String::from_utf8_lossy(&out.stderr).into_owned();
    let resumen = texto.rsplit("Integrated loudness:").next()?;
    let linea = resumen.lines().find(|l| l.trim_start().starts_with("I:"))?;
    linea.split_whitespace().nth(1)?.parse().ok()
}

#[test]
fn sonoridad_coincide_con_ebur128_de_ffmpeg() {
    let ok = Command::new("ffmpeg").arg("-version").output().map(|o| o.status.success()).unwrap_or(false);
    if !ok {
        eprintln!("ffmpeg no está; se omite la comparación de sonoridad");
        return;
    }
    let wav = temp("tono-3s.wav");
    let gen = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=1000:duration=3:sample_rate=48000", "-ac", "2", "-c:a", "pcm_s16le"])
        .arg(&wav)
        .status()
        .unwrap();
    assert!(gen.success());
    let salida = temp("tono-3s.mmpt2");
    importa("wav", &wav, &salida);
    let mmpt = fs::read(&salida).unwrap();
    let c = Mmpt2::open(&mmpt).unwrap();
    let ours = loud::Loudness::decode(c.block(*b"LOUD").unwrap().payload).unwrap().integrated_lufs as f64;
    let theirs = lufs_de_ffmpeg(&wav).expect("ffmpeg debe dar la sonoridad");
    assert!((ours - theirs).abs() < 0.5, "nuestro {ours:.2} LUFS, ffmpeg {theirs:.2} LUFS");
}

#[test]
fn dano_en_el_mmpt2_no_provoca_panic() {
    let salida = temp("dano.mmpt2");
    importa("wav", &fixtures("wav/ref_s16.wav"), &salida);
    let bytes = fs::read(&salida).unwrap();
    for i in (0..bytes.len()).step_by(7) {
        let mut copia = bytes.clone();
        copia[i] ^= 0x5A;
        if let Ok(c) = Mmpt2::open(&copia) {
            for b in c.blocks() {
                let _ = gosbi::decode(b.payload);
                let _ = loud::Loudness::decode(b.payload);
                let _ = SeekTable::decode(b.payload);
                let _ = Trak::decode(b.payload);
            }
        }
    }
    // Un archivo cortado siempre es error.
    assert!(v2::Mmpt2::open(&bytes[..bytes.len() / 2]).is_err());
}

#[test]
fn wav_no_valido_falla_sin_salida() {
    let dir = temp("malo");
    fs::create_dir_all(dir.parent().unwrap()).unwrap();
    let falso = dir.with_extension("wav");
    fs::write(&falso, b"RIFF no es un wav").unwrap();
    let salida = dir.with_extension("mmpt2");
    let estado = Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg("wav")
        .arg(&falso)
        .arg(&salida)
        .status()
        .unwrap();
    assert!(!estado.success());
    assert!(!salida.exists());
}
