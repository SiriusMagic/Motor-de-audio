//! convertidor: traduce entre formatos ajenos y MMPT.
//!
//! Único lugar donde viven formatos ajenos (AAC, MP4, MP3...). El motor y la app solo
//! leen y escriben `.mmpt2` y `.mmpt5`.
//!
//! Uso:
//!   convertidor wav  <entrada.wav>  <salida.mmpt2>   importa WAV (sin pérdida)
//!   convertidor flac <entrada.flac> <salida.mmpt2>   importa FLAC (sin pérdida, con sus etiquetas)
//!   convertidor aac  <entrada.m4a>  <salida.mmpt2>   importa AAC (M4A/MP4), con pérdida en la fuente
//!   convertidor mp3  <entrada.mmpt> <salida.mp3> [kbps]  exporta para compartir

mod lame;

use std::{env, fs, path::Path, process};

use convertidor::con_perdida;
use convertidor::importa::{flac, wav};
use convertidor::mmpt::{pcm_from_mmpt, write_mmpt2, Ficha};

fn main() {
    if let Err(e) = run() {
        eprintln!("convertidor: {e}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let uso = "uso: convertidor wav|flac|aac|mp3-lee|ogg-lee <entrada> <salida.mmpt2> | convertidor mp3 <entrada.mmpt> <salida.mp3> [kbps]";
    match args.get(1).map(String::as_str) {
        Some("wav") if args.len() == 4 => importa_wav(Path::new(&args[2]), Path::new(&args[3])),
        Some("flac") if args.len() == 4 => importa_flac(Path::new(&args[2]), Path::new(&args[3])),
        Some("aac") if args.len() == 4 => importa_con_perdida(Path::new(&args[2]), Path::new(&args[3]), "AAC (MP4/M4A)"),
        Some("mp3-lee") if args.len() == 4 => importa_con_perdida(Path::new(&args[2]), Path::new(&args[3]), "MP3"),
        Some("ogg-lee") if args.len() == 4 => importa_con_perdida(Path::new(&args[2]), Path::new(&args[3]), "Vorbis (Ogg)"),
        Some("mp3") if args.len() == 4 || args.len() == 5 => {
            let kbps: i32 = match args.get(4) {
                Some(s) => s.parse().map_err(|_| "kbps no válido".to_string())?,
                None => 192,
            };
            exporta_mp3(Path::new(&args[2]), Path::new(&args[3]), kbps)
        }
        _ => Err(uso.into()),
    }
}

fn titulo_de(entrada: &Path) -> String {
    entrada.file_stem().and_then(|s| s.to_str()).unwrap_or("sin título").to_owned()
}

fn guarda(salida: &Path, bytes: Vec<u8>) -> Result<(), String> {
    fs::write(salida, bytes).map_err(|e| format!("escribir salida: {e}"))
}

fn importa_wav(entrada: &Path, salida: &Path) -> Result<(), String> {
    let data = fs::read(entrada).map_err(|e| format!("leer entrada: {e}"))?;
    let pcm = wav::decode(&data).map_err(|e| format!("WAV: {e}"))?;
    let ficha = Ficha {
        titulo: titulo_de(entrada),
        origen: "WAV (PCM), sin pérdida".into(),
        ..Ficha::default()
    };
    guarda(salida, write_mmpt2(&pcm, &ficha)?)
}

fn importa_flac(entrada: &Path, salida: &Path) -> Result<(), String> {
    let data = fs::read(entrada).map_err(|e| format!("leer entrada: {e}"))?;
    let pcm = flac::decode(&data).map_err(|e| format!("FLAC: {e}"))?;
    let etiquetas = flac::read_comments(&data);
    let buscar = |clave: &str| etiquetas.iter().find(|(k, _)| k == clave).map(|(_, v)| v.clone());
    let ficha = Ficha {
        titulo: buscar("TITLE").unwrap_or_else(|| titulo_de(entrada)),
        artista: buscar("ARTIST").unwrap_or_default(),
        album: buscar("ALBUM").unwrap_or_default(),
        etiquetas,
        origen: "FLAC, sin pérdida".into(),
    };
    guarda(salida, write_mmpt2(&pcm, &ficha)?)
}

fn importa_con_perdida(entrada: &Path, salida: &Path, formato: &str) -> Result<(), String> {
    let pcm = con_perdida::decodifica(entrada)?;
    let ficha = Ficha {
        titulo: titulo_de(entrada),
        origen: format!("{formato}, con pérdida; decodificado a PCM de 24 bits"),
        ..Ficha::default()
    };
    guarda(salida, write_mmpt2(&pcm, &ficha)?)
}

fn exporta_mp3(entrada: &Path, salida: &Path, kbps: i32) -> Result<(), String> {
    let data = fs::read(entrada).map_err(|e| format!("leer entrada: {e}"))?;
    let pcm = pcm_from_mmpt(&data)?;
    let mp3 = lame::encode_mp3(&pcm, kbps)?;
    fs::write(salida, mp3).map_err(|e| format!("escribir salida: {e}"))
}
