//! convertidor: traduce entre formatos ajenos y MMPT.
//!
//! Único lugar donde viven formatos ajenos (AAC, MP4, MP3...). El motor y la app solo
//! leen y escriben `.mmpt2` y `.mmpt5`.
//!
//! Uso:
//!   convertidor aac <entrada.m4a|mp4> <salida.mmpt2>   importa AAC a MMPT (sin pérdida desde el PCM)
//!   convertidor mp3 <entrada.mmpt> <salida.mp3> [kbps] exporta para compartir

mod aac;
mod lame;
mod mmpt;

use std::{env, fs, path::Path, process};

use mmpt::{pcm_from_mmpt, write_mmpt2};

fn main() {
    if let Err(e) = run() {
        eprintln!("convertidor: {e}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let uso = "uso: convertidor aac <entrada> <salida.mmpt2> | convertidor mp3 <entrada.mmpt> <salida.mp3> [kbps]";
    match args.get(1).map(String::as_str) {
        Some("aac") if args.len() == 4 => importa_aac(Path::new(&args[2]), Path::new(&args[3])),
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

fn importa_aac(entrada: &Path, salida: &Path) -> Result<(), String> {
    let pcm = aac::decode_aac(entrada)?;
    let titulo = entrada.file_stem().and_then(|s| s.to_str()).unwrap_or("sin título");
    let bytes = write_mmpt2(&pcm, titulo, "AAC (MP4/M4A), con pérdida; decodificado a PCM de 24 bits")?;
    fs::write(salida, bytes).map_err(|e| format!("escribir salida: {e}"))
}

fn exporta_mp3(entrada: &Path, salida: &Path, kbps: i32) -> Result<(), String> {
    let data = fs::read(entrada).map_err(|e| format!("leer entrada: {e}"))?;
    let pcm = pcm_from_mmpt(&data)?;
    let mp3 = lame::encode_mp3(&pcm, kbps)?;
    fs::write(salida, mp3).map_err(|e| format!("escribir salida: {e}"))
}
