//! convertidor: traduce formatos ajenos (WAV, FLAC, AAC/M4A/MP4, MP3, Vorbis) a `.mmpt2`.
//!
//! Único lugar donde viven formatos ajenos. El motor y la app solo leen y escriben `.mmpt2` y `.mmpt5`.
//! Es una biblioteca (la usa Stone para convertir en Ajustes) y un binario de línea de comandos
//! (`src/main.rs`), que además exporta a MP3 con LAME del sistema. La exportación no está en la biblioteca.

pub mod con_perdida;
pub mod importa;
pub mod mmpt;

use importa::{flac, wav};
use mmpt::{write_mmpt2, Ficha};

/// Convierte el contenido de un archivo de audio (cualquier formato soportado) a `.mmpt2`.
///
/// El formato se reconoce por el contenido (cabecera RIFF, fLaC, o Symphonia para MP3/AAC/Vorbis).
/// `extension` solo sirve de pista, y `titulo` es el de reserva si el archivo no trae etiquetas.
/// Nunca entra en pánico con datos dañados: devuelve `Err`.
pub fn a_mmpt2(data: &[u8], extension: &str, titulo: &str) -> Result<Vec<u8>, String> {
    let ext = extension.to_ascii_lowercase();
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        let pcm = wav::decode(data).map_err(|e| format!("WAV: {e}"))?;
        let ficha = Ficha { titulo: titulo.into(), origen: "WAV (PCM), sin pérdida".into(), ..Ficha::default() };
        return write_mmpt2(&pcm, &ficha);
    }
    if data.starts_with(b"fLaC") {
        let pcm = flac::decode(data).map_err(|e| format!("FLAC: {e}"))?;
        let etiquetas = flac::read_comments(data);
        let buscar = |clave: &str| etiquetas.iter().find(|(k, _)| k == clave).map(|(_, v)| v.clone());
        let ficha = Ficha {
            titulo: buscar("TITLE").unwrap_or_else(|| titulo.into()),
            artista: buscar("ARTIST").unwrap_or_default(),
            album: buscar("ALBUM").unwrap_or_default(),
            etiquetas,
            origen: "FLAC, sin pérdida".into(),
        };
        return write_mmpt2(&pcm, &ficha);
    }
    let origen = match ext.as_str() {
        "m4a" | "mp4" | "aac" | "m4b" => "AAC (MP4/M4A), con pérdida",
        "mp3" => "MP3, con pérdida",
        "ogg" | "oga" => "Vorbis (Ogg), con pérdida",
        _ => "audio con pérdida",
    };
    let pcm = con_perdida::decodifica_bytes(data.to_vec(), &ext)?;
    let ficha = Ficha {
        titulo: titulo.into(),
        origen: format!("{origen}; decodificado a PCM de 24 bits"),
        ..Ficha::default()
    };
    write_mmpt2(&pcm, &ficha)
}
