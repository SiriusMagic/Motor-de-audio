//! Lectores MP3 y Vorbis (Ogg) del convertidor.
//! El audio de prueba y la referencia los genera ffmpeg (oráculo de prueba, regla 5). Si ffmpeg
//! no está, la prueba se omite. La comparación es de energía y de cruces por cero, porque los
//! decodificadores distintos no dan bits idénticos con pérdida.

use std::{fs, path::PathBuf, process::Command};

fn dir_temporal(nombre: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("convertidor-{nombre}-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ffmpeg_disponible() -> bool {
    Command::new("ffmpeg").arg("-version").output().map(|o| o.status.success()).unwrap_or(false)
}

/// Genera 2 s de tono de 440 Hz, estéreo, con el códec y el contenedor pedidos.
fn genera_fuente(salida: &std::path::Path, codec: &str, extra: &[&str]) {
    let ok = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i", "sine=frequency=440:duration=2:sample_rate=44100", "-ac", "2", "-c:a", codec])
        .args(extra)
        .arg(salida)
        .status()
        .unwrap()
        .success();
    assert!(ok, "ffmpeg no pudo generar {codec}");
}

/// PCM de referencia que decodifica ffmpeg, como f32 intercalado a 44,1 kHz estéreo.
fn referencia_ffmpeg(entrada: &std::path::Path) -> Vec<f32> {
    let out = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(entrada)
        .args(["-f", "f32le", "-ac", "2", "-ar", "44100", "-"])
        .output()
        .unwrap();
    assert!(out.status.success());
    out.stdout.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

/// Lee un `.mmpt2` escrito por el convertidor y devuelve (tasa, canales, muestras de 24 bits).
fn lee_mmpt2(ruta: &std::path::Path) -> (u32, u8, Vec<i32>) {
    let bytes = fs::read(ruta).unwrap();
    let c = mmpt_core::v2::Mmpt2::open(&bytes).expect("salida MMPT v2 válida");
    assert!(c.is_playable());
    let pcm = mmpt_core::gosbi::decode(c.block(*b"AUDF").unwrap().payload).unwrap();
    (pcm.sample_rate, pcm.channels, pcm.samples)
}

fn energia_rms(muestras: impl Iterator<Item = f64>, n: usize) -> f64 {
    let suma: f64 = muestras.map(|x| x * x).sum();
    (suma / n as f64).sqrt()
}

/// Cruces por cero del canal izquierdo: un tono de 440 Hz durante 2 s da unos 1760.
fn cruces_izquierda(muestras: &[f64]) -> usize {
    muestras.chunks_exact(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).filter(|w| (w[0] < 0.0) != (w[1] < 0.0)).count()
}

fn importa(subcomando: &str, entrada: &std::path::Path, salida: &std::path::Path) -> std::process::ExitStatus {
    Command::new(env!("CARGO_BIN_EXE_convertidor"))
        .arg(subcomando)
        .arg(entrada)
        .arg(salida)
        .status()
        .unwrap()
}

/// Compara el lector del convertidor con ffmpeg sobre el mismo archivo.
fn compara_con_ffmpeg(subcomando: &str, fuente: &std::path::Path, dir: &std::path::Path) {
    let mmpt = dir.join("salida.mmpt2");
    let estado = importa(subcomando, fuente, &mmpt);
    assert!(estado.success(), "{subcomando} falló");

    let (tasa, canales, muestras) = lee_mmpt2(&mmpt);
    assert_eq!(tasa, 44_100);
    assert_eq!(canales, 2);

    let ref_f32 = referencia_ffmpeg(fuente);
    // Dos segundos; el retardo del codificador (sin gapless) pesa como mucho 50 ms.
    let frames = muestras.len() / 2;
    let frames_ref = ref_f32.len() / 2;
    assert!((frames as i64 - frames_ref as i64).abs() < 2205, "duración: {frames} frente a {frames_ref}");

    let propios: Vec<f64> = muestras.iter().map(|&x| f64::from(x) / 8_388_607.0).collect();
    let refs: Vec<f64> = ref_f32.iter().map(|&x| f64::from(x)).collect();

    let rms_propio = energia_rms(propios.iter().copied(), propios.len());
    let rms_ref = energia_rms(refs.iter().copied(), refs.len());
    // El tono de lavfi tiene amplitud 1/8 (RMS ≈ 0,088); por debajo de la mitad sería un fallo.
    assert!(rms_propio > 0.5 * rms_ref, "el audio importado está casi en silencio");
    assert!((rms_propio - rms_ref).abs() / rms_ref < 0.02, "energía: {rms_propio} frente a {rms_ref}");

    let cr_propio = cruces_izquierda(&propios) as i64;
    let cr_ref = cruces_izquierda(&refs) as i64;
    assert!((cr_propio - cr_ref).abs() <= 4, "cruces por cero: {cr_propio} frente a {cr_ref}");
    assert!((cr_propio - 1760).abs() < 40, "frecuencia fuera de 440 Hz: {cr_propio} cruces");
}

#[test]
fn mp3_coincide_con_ffmpeg() {
    if !ffmpeg_disponible() {
        eprintln!("ffmpeg no está; se omite");
        return;
    }
    let dir = dir_temporal("mp3");
    let fuente = dir.join("tono.mp3");
    genera_fuente(&fuente, "libmp3lame", &["-b:a", "192k"]);
    compara_con_ffmpeg("mp3-lee", &fuente, &dir);
}

#[test]
fn vorbis_en_ogg_coincide_con_ffmpeg() {
    if !ffmpeg_disponible() {
        eprintln!("ffmpeg no está; se omite");
        return;
    }
    let dir = dir_temporal("ogg");
    let fuente = dir.join("tono.ogg");
    genera_fuente(&fuente, "libvorbis", &["-q:a", "5"]);
    compara_con_ffmpeg("ogg-lee", &fuente, &dir);
}

#[test]
fn archivos_truncados_y_alterados_no_hacen_panic() {
    if !ffmpeg_disponible() {
        eprintln!("ffmpeg no está; se omite");
        return;
    }
    let dir = dir_temporal("dano");
    let fuentes: [(&str, &str, &str, &[&str]); 2] = [
        ("mp3-lee", "tono.mp3", "libmp3lame", &["-b:a", "192k"]),
        ("ogg-lee", "tono.ogg", "libvorbis", &["-q:a", "5"]),
    ];
    for (sub, nombre, codec, args) in fuentes {
        let fuente = dir.join(nombre);
        genera_fuente(&fuente, codec, args);
        let bytes = fs::read(&fuente).unwrap();

        for corte in [bytes.len() / 2, bytes.len() / 3, 1000, 37] {
            let ruta = dir.join(format!("corto-{corte}-{nombre}"));
            fs::write(&ruta, &bytes[..corte.min(bytes.len())]).unwrap();
            let salida = dir.join(format!("corto-{corte}.mmpt2"));
            let estado = importa(sub, &ruta, &salida);
            // Un error limpio (código 1) o éxito parcial; nunca un pánico (código 101).
            assert_ne!(estado.code(), Some(101), "pánico con {nombre} truncado a {corte}");
        }

        let mut alterado = bytes.clone();
        for i in (200..alterado.len()).step_by(97) {
            alterado[i] ^= 0xA5;
        }
        let ruta = dir.join(format!("alterado-{nombre}"));
        fs::write(&ruta, &alterado).unwrap();
        let salida = dir.join("alterado.mmpt2");
        let estado = importa(sub, &ruta, &salida);
        assert_ne!(estado.code(), Some(101), "pánico con {nombre} alterado");
    }
}

#[test]
fn rechaza_archivo_que_no_es_mp3_ni_ogg() {
    let dir = dir_temporal("falso");
    for (sub, nombre) in [("mp3-lee", "falso.mp3"), ("ogg-lee", "falso.ogg")] {
        let falso = dir.join(nombre);
        fs::write(&falso, "esto no es audio con pérdida".as_bytes()).unwrap();
        let salida = dir.join(format!("nada-{nombre}.mmpt2"));
        let estado = importa(sub, &falso, &salida);
        assert!(!estado.success(), "{nombre} debía fallar");
        assert!(!salida.exists());
    }
}
