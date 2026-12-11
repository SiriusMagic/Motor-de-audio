//! MP4 (H.264 + AAC) → `.mmpt5` con el códec propio GSBV, medido de ida y vuelta.
//!
//! ffmpeg solo hace de oráculo: crea el MP4 de prueba y decodifica sus imágenes a I420 (lo que en Stone hace el
//! decodificador del teléfono durante la conversión). Lo demás es nuestro: el lector MP4, el sonido, el códec, el
//! contenedor y la lectura de vuelta.

use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

use convertidor::importa::mp4;
use convertidor::mmpt::Ficha;
use convertidor::video::{self, EscritorMmpt5, Fuente};
use mmpt_core::gosbi;
use mmpt_core::v2::{Mmpt2, PROFILE_VIDEO};
use mmpt_core::video::cuadro::Cuadro;
use mmpt_core::video::gsbv::Decodificador;
use mmpt_core::video::vidf::{clave_antes, Vidf};

fn tmp(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join("convertidor-video");
    std::fs::create_dir_all(&d).unwrap();
    d.join(nombre)
}

/// MP4 de prueba: patrón en movimiento de `w`x`h`, 25 cuadros/s, `segundos`, con un tono de 440 Hz (AAC) si `sonido`.
fn crea_mp4(nombre: &str, w: usize, h: usize, segundos: u32, sonido: bool) -> PathBuf {
    let salida = tmp(nombre);
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    cmd.args(["-f", "lavfi", "-i"]);
    cmd.arg(format!("testsrc2=size={w}x{h}:rate=25:duration={segundos}"));
    if sonido {
        cmd.args(["-f", "lavfi", "-i", &format!("sine=frequency=440:duration={segundos}"), "-c:a", "aac"]);
    }
    cmd.args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "25", "-bf", "2"]);
    cmd.arg(&salida);
    assert!(cmd.status().unwrap().success(), "ffmpeg no pudo crear {nombre}");
    salida
}

/// Imágenes I420 sin girar, en orden de presentación (oráculo).
fn imagenes(mp4: &Path, w: usize, h: usize) -> Vec<Vec<u8>> {
    let out = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-noautorotate", "-i"])
        .arg(mp4)
        .args(["-f", "rawvideo", "-pix_fmt", "yuv420p", "-"])
        .output()
        .unwrap();
    assert!(out.status.success());
    out.stdout.chunks_exact(w * h * 3 / 2).map(<[u8]>::to_vec).collect()
}

/// Convierte como Stone: lector MP4 propio para tamaño, giro e instantes; sonido con el decodificador del convertidor.
fn convierte(mp4: &Path) -> (Vec<u8>, Vec<Vec<u8>>, Fuente) {
    let info = mp4::probe(&mut File::open(mp4).unwrap()).unwrap();
    let v = &info.video;
    let fuente = Fuente { ancho: v.width as usize, alto: v.height as usize, giro: v.rotation, fps_num: 25, fps_den: 1 };
    let pcm = if info.has_audio {
        convertidor::con_perdida::decodifica_archivo(File::open(mp4).unwrap(), "mp4").unwrap()
    } else {
        video::silencio(info.duration_ms)
    };
    let ficha = Ficha { titulo: "Prueba".into(), origen: "MP4 (H.264)".into(), ..Default::default() };
    let mut e = EscritorMmpt5::empieza(Cursor::new(Vec::new()), &pcm, &ficha, fuente, video::ajustes_para(&fuente)).unwrap();
    let imgs = imagenes(mp4, fuente.ancho, fuente.alto);
    let mut pts: Vec<i64> = v.samples.iter().map(|s| s.pts_us).collect();
    pts.sort_unstable();
    assert_eq!(imgs.len(), pts.len());
    for (img, t) in imgs.iter().zip(&pts) {
        e.cuadro(img, *t).unwrap();
    }
    (e.termina().unwrap().into_inner(), imgs, fuente)
}

#[test]
fn mp4_a_mmpt5_ida_y_vuelta() {
    let mp4 = crea_mp4("ida.mp4", 320, 240, 2, true);
    let (archivo, imgs, fuente) = convierte(&mp4);

    let c = Mmpt2::open(&archivo).unwrap();
    assert_eq!(c.profile(), PROFILE_VIDEO);
    assert!(c.is_playable());
    let pcm = gosbi::decode(c.block(*b"AUDF").unwrap().payload).unwrap();
    assert_eq!((pcm.sample_rate, pcm.channels), (44_100, 1));
    assert!(pcm.samples.len() as u64 >= 44_100 * 19 / 10);

    let v = Vidf::abre(c.block(*b"VIDF").unwrap().payload).unwrap();
    assert_eq!((v.cabecera.ancho, v.cabecera.alto, v.cabecera.giro), (320, 240, 0));
    assert_eq!(v.indice.len(), 50);
    assert_eq!(v.indice[1].instante_us, 40_000);
    let claves: Vec<usize> = (0..50).filter(|&i| v.indice[i].clave).collect();
    assert_eq!(claves, [0], "un cuadro clave cada dos segundos");

    let mut d = Decodificador::new(320, 240).unwrap();
    let mut peor = f64::INFINITY;
    let mut suma = 0.0;
    for (i, img) in imgs.iter().enumerate() {
        let r = d.decodifica(v.cuadro(i).unwrap()).unwrap();
        let o = Cuadro::desde_i420(fuente.ancho, fuente.alto, img).unwrap();
        let p = r.psnr_luma(&o);
        peor = peor.min(p);
        suma += p;
    }
    let bytes = c.block(*b"VIDF").unwrap().payload.len();
    let kbps = bytes as f64 * 8.0 / 2.0 / 1000.0;
    eprintln!("320x240 2 s: {:.1} dB de media, {peor:.1} dB el peor, {kbps:.0} kbit/s", suma / 50.0);
    assert!(peor > 30.0, "PSNR {peor:.1} dB");
    assert!(kbps < 2000.0, "{kbps:.0} kbit/s");
}

#[test]
fn girado_y_sin_sonido() {
    // H.265 de 160x120 con giro (fixture del lector MP4): ffmpeg -display_rotation 90 es antihorario, así que
    // Android (y nuestro lector) lo leen como 270.
    let mp4 = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mp4/hevc_rot.mp4");
    let (archivo, imgs, fuente) = convierte(&mp4);
    assert_eq!((fuente.ancho, fuente.alto, fuente.giro), (160, 120, 270));
    let c = Mmpt2::open(&archivo).unwrap();
    let pcm = gosbi::decode(c.block(*b"AUDF").unwrap().payload).unwrap();
    assert_eq!((pcm.sample_rate, pcm.channels), (8000, 1));
    assert!(pcm.samples.iter().all(|&s| s == 0));
    let v = Vidf::abre(c.block(*b"VIDF").unwrap().payload).unwrap();
    assert_eq!((v.cabecera.ancho, v.cabecera.alto), (120, 160), "se guarda ya derecho");
    let mut d = Decodificador::new(120, 160).unwrap();
    for (i, img) in imgs.iter().enumerate() {
        let r = d.decodifica(v.cuadro(i).unwrap()).unwrap();
        let derecho = video::prepara(img, &fuente, (120, 160)).unwrap();
        assert!(r.psnr_luma(&derecho) > 30.0, "cuadro {i}");
    }
}

#[test]
fn saltar_empieza_en_un_cuadro_clave() {
    let mp4 = crea_mp4("salto.mp4", 128, 96, 3, true);
    let (archivo, _, _) = convierte(&mp4);
    let c = Mmpt2::open(&archivo).unwrap();
    let v = Vidf::abre(c.block(*b"VIDF").unwrap().payload).unwrap();
    let i = clave_antes(&v.indice, 2_100_000).unwrap();
    assert_eq!(v.indice[i].instante_us, 2_000_000);
    let mut d = Decodificador::new(128, 96).unwrap();
    for j in i..v.indice.len() {
        d.decodifica(v.cuadro(j).unwrap()).unwrap();
    }
}

#[test]
fn un_mmpt5_daniado_no_entra_en_panico() {
    let mp4 = crea_mp4("dano.mp4", 64, 48, 1, false);
    let (archivo, _, _) = convierte(&mp4);
    let mut s = 9u32;
    for _ in 0..300 {
        let mut m = archivo.clone();
        for _ in 0..3 {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let i = s as usize % m.len();
            m[i] ^= 1 << (s % 8);
        }
        let Ok(c) = Mmpt2::open(&m) else { continue };
        let Some(b) = c.block(*b"VIDF") else { continue };
        let Ok(v) = Vidf::abre(b.payload) else { continue };
        let Ok(mut d) = Decodificador::new(v.cabecera.ancho as usize, v.cabecera.alto as usize) else { continue };
        for i in 0..v.indice.len() {
            let _ = d.decodifica(v.cuadro(i).unwrap_or_default());
        }
    }
}
