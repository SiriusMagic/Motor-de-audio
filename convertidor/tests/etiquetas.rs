//! Las etiquetas, la portada y la letra de la fuente llegan al `.mmpt2` (HEAD, TAGS, PICT, LYRC).
//! ffmpeg solo fabrica las fuentes (oráculo de pruebas); si no está instalado, las pruebas que lo necesitan se saltan.

use std::path::{Path, PathBuf};
use std::process::Command;

use convertidor::{a_mmpt2, completa_ficha};
use mmpt_core::meta::{head::Head, lyrc::Lyrics, pict::Picture, tags::Tags};
use mmpt_core::v2::Mmpt2;

fn dir_temporal(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("convertidor-etiquetas-{nombre}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn ffmpeg_disponible() -> bool {
    Command::new("ffmpeg").arg("-version").output().map(|o| o.status.success()).unwrap_or(false)
}

fn ffmpeg(args: &[&str]) {
    let st = Command::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-y"]).args(args).status().unwrap();
    assert!(st.success(), "ffmpeg {args:?}");
}

/// Portada PNG de 16×16 hecha por ffmpeg.
fn portada(dir: &Path) -> PathBuf {
    let p = dir.join("portada.png");
    ffmpeg(&["-f", "lavfi", "-i", "color=c=red:s=16x16", "-frames:v", "1", p.to_str().unwrap()]);
    p
}

const ETIQUETAS: [&str; 10] = [
    "-metadata", "title=Canción de prueba", "-metadata", "artist=Mr.Kitty", "-metadata", "album=Time",
    "-metadata", "date=2014", "-metadata", "genre=Synthwave",
];

struct Leido {
    head: Head,
    tags: Vec<(String, String)>,
    pict: Option<Picture>,
    lyrc: Option<Lyrics>,
    audf: Vec<u8>,
}

fn lee(mmpt2: &[u8]) -> Leido {
    let c = Mmpt2::open(mmpt2).unwrap();
    Leido {
        head: Head::decode(c.block(*b"HEAD").unwrap().payload).unwrap(),
        tags: c.block(*b"TAGS").map(|b| Tags::decode(b.payload).unwrap().entries).unwrap_or_default(),
        pict: c.block(*b"PICT").map(|b| Picture::decode(b.payload).unwrap()),
        lyrc: c.block(*b"LYRC").map(|b| Lyrics::decode(b.payload).unwrap()),
        audf: c.block(*b"AUDF").unwrap().payload.to_vec(),
    }
}

fn tag<'a>(l: &'a Leido, k: &str) -> Option<&'a str> {
    l.tags.iter().find(|(c, _)| c == k).map(|(_, v)| v.as_str())
}

fn comprueba_ficha(l: &Leido, con_portada: bool, png: &[u8]) {
    assert_eq!(l.head.title, "Canción de prueba");
    assert_eq!(l.head.artist, "Mr.Kitty");
    assert_eq!(l.head.album, "Time");
    assert_eq!(l.head.year, 2014);
    assert_eq!(tag(l, "GENRE"), Some("Synthwave"));
    assert_eq!(tag(l, "FUENTE_LEIDA"), Some("1"));
    if con_portada {
        let p = l.pict.as_ref().expect("portada");
        assert_eq!(p.mime, "image/png");
        assert_eq!(p.data, png);
    }
}

#[test]
fn mp3_con_id3_portada_y_letra() {
    if !ffmpeg_disponible() {
        eprintln!("ffmpeg no está: prueba saltada");
        return;
    }
    let dir = dir_temporal("mp3");
    let png_path = portada(&dir);
    let png = std::fs::read(&png_path).unwrap();
    let mp3 = dir.join("a.mp3");
    let mut args = vec!["-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-i", png_path.to_str().unwrap(),
        "-map", "0:a", "-map", "1:v", "-c:a", "libmp3lame", "-c:v", "copy", "-id3v2_version", "3",
        "-disposition:v", "attached_pic", "-metadata", "lyrics=[00:01.00]Primera\n[00:02.50]Segunda"];
    args.extend_from_slice(&ETIQUETAS);
    args.push(mp3.to_str().unwrap());
    ffmpeg(&args);
    let out = a_mmpt2(&std::fs::read(&mp3).unwrap(), "mp3", "reserva").unwrap();
    let l = lee(&out);
    comprueba_ficha(&l, true, &png);
    let letra = l.lyrc.as_ref().expect("letra USLT");
    let v: Vec<_> = letra.lines.iter().map(|x| (x.start_ms, x.text.as_str())).collect();
    assert_eq!(v, vec![(1000, "Primera"), (2500, "Segunda")]);
    let _ = std::fs::remove_dir_all(dir);
}

/// Etiqueta ID3v2.3 con un marco USLT de verdad (como lo escriben los editores de etiquetas), delante de un MP3.
fn con_uslt(mp3_sin_etiquetas: &[u8], letra: &str) -> Vec<u8> {
    let mut cuerpo = vec![0u8]; // ISO-8859-1
    cuerpo.extend_from_slice(b"spa");
    cuerpo.push(0); // descripción vacía
    cuerpo.extend_from_slice(letra.as_bytes());
    let mut marco = b"USLT".to_vec();
    marco.extend_from_slice(&(cuerpo.len() as u32).to_be_bytes());
    marco.extend_from_slice(&[0, 0]);
    marco.extend_from_slice(&cuerpo);
    let n = marco.len() as u32;
    let mut out = b"ID3\x03\x00\x00".to_vec();
    out.extend_from_slice(&[(n >> 21) as u8 & 0x7F, (n >> 14) as u8 & 0x7F, (n >> 7) as u8 & 0x7F, n as u8 & 0x7F]);
    out.extend_from_slice(&marco);
    out.extend_from_slice(mp3_sin_etiquetas);
    out
}

#[test]
fn mp3_con_marco_uslt_real() {
    if !ffmpeg_disponible() {
        return;
    }
    let dir = dir_temporal("uslt");
    let mp3 = dir.join("a.mp3");
    ffmpeg(&["-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-c:a", "libmp3lame", "-map_metadata", "-1",
        mp3.to_str().unwrap()]);
    let datos = con_uslt(&std::fs::read(&mp3).unwrap(), "Verso uno\nVerso dos");
    let l = lee(&a_mmpt2(&datos, "mp3", "reserva").unwrap());
    let v: Vec<_> = l.lyrc.as_ref().expect("letra").lines.iter().map(|x| (x.start_ms, x.text.clone())).collect();
    assert_eq!(v, vec![(0, "Verso uno".to_string()), (0, "Verso dos".to_string())]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn m4a_con_ilst_y_portada() {
    if !ffmpeg_disponible() {
        return;
    }
    let dir = dir_temporal("m4a");
    let png_path = portada(&dir);
    let png = std::fs::read(&png_path).unwrap();
    let m4a = dir.join("a.m4a");
    let mut args = vec!["-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-i", png_path.to_str().unwrap(),
        "-map", "0:a", "-map", "1:v", "-c:a", "aac", "-c:v", "copy", "-disposition:v", "attached_pic"];
    args.extend_from_slice(&ETIQUETAS);
    args.push(m4a.to_str().unwrap());
    ffmpeg(&args);
    let l = lee(&a_mmpt2(&std::fs::read(&m4a).unwrap(), "m4a", "reserva").unwrap());
    comprueba_ficha(&l, true, &png);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn ogg_y_flac_con_comentarios() {
    if !ffmpeg_disponible() {
        return;
    }
    let dir = dir_temporal("vorbis");
    for (nombre, codec) in [("a.ogg", "libvorbis"), ("a.flac", "flac")] {
        let ruta = dir.join(nombre);
        let mut args = vec!["-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-c:a", codec,
            "-metadata", "lyrics=Sin tiempos\nOtra línea"];
        args.extend_from_slice(&ETIQUETAS);
        args.push(ruta.to_str().unwrap());
        ffmpeg(&args);
        let ext = nombre.rsplit('.').next().unwrap();
        let l = lee(&a_mmpt2(&std::fs::read(&ruta).unwrap(), ext, "reserva").unwrap());
        comprueba_ficha(&l, false, &[]);
        let letra = l.lyrc.as_ref().unwrap_or_else(|| panic!("{nombre}: sin letra"));
        let v: Vec<_> = letra.lines.iter().map(|x| (x.start_ms, x.text.as_str())).collect();
        assert_eq!(v, vec![(0, "Sin tiempos"), (0, "Otra línea")], "{nombre}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sin_etiquetas_usa_el_titulo_de_reserva() {
    if !ffmpeg_disponible() {
        return;
    }
    let dir = dir_temporal("sin");
    let mp3 = dir.join("a.mp3");
    ffmpeg(&["-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-c:a", "libmp3lame",
        "-map_metadata", "-1", "-write_xing", "0", mp3.to_str().unwrap()]);
    let l = lee(&a_mmpt2(&std::fs::read(&mp3).unwrap(), "mp3", "Mi canción").unwrap());
    assert_eq!(l.head.title, "Mi canción");
    assert!(l.pict.is_none());
    assert_eq!(tag(&l, "FUENTE_LEIDA"), Some("1"));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn completar_ficha_no_toca_el_audio() {
    if !ffmpeg_disponible() {
        return;
    }
    let dir = dir_temporal("completa");
    let png_path = portada(&dir);
    let png = std::fs::read(&png_path).unwrap();
    let mp3 = dir.join("a.mp3");
    let mut args = vec!["-f", "lavfi", "-i", "sine=frequency=440:duration=1", "-i", png_path.to_str().unwrap(),
        "-map", "0:a", "-map", "1:v", "-c:a", "libmp3lame", "-c:v", "copy", "-id3v2_version", "3",
        "-disposition:v", "attached_pic"];
    args.extend_from_slice(&ETIQUETAS);
    args.push(mp3.to_str().unwrap());
    ffmpeg(&args);
    let fuente = std::fs::read(&mp3).unwrap();
    // Un .mmpt2 «viejo»: el WAV de los fixtures, sin etiquetas.
    let wav = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wav/ref_s16.wav")).unwrap();
    let viejo = a_mmpt2(&wav, "wav", "_Nombre_del_archivo_").unwrap();
    let antes = lee(&viejo);
    let nuevo = completa_ficha(&viejo, &fuente, "mp3", "reserva").unwrap();
    let l = lee(&nuevo);
    comprueba_ficha(&l, true, &png);
    assert_eq!(l.audf, antes.audf, "el audio no cambia");
    assert_eq!(l.head.duration_frames, antes.head.duration_frames);
    assert_eq!(l.head.sample_rate, antes.head.sample_rate);
    assert!(Mmpt2::open(&nuevo).unwrap().block(*b"ORIG").is_some(), "ORIG se conserva");
    // Dañado o no-MMPT: error, nunca pánico.
    assert!(completa_ficha(b"basura", &fuente, "mp3", "x").is_err());
    assert!(completa_ficha(&viejo[..viejo.len() / 2], &fuente, "mp3", "x").is_err());
    let _ = std::fs::remove_dir_all(dir);
}
