//! convertidor: traduce formatos ajenos (WAV, FLAC, AAC/M4A/MP4, MP3, Vorbis) a `.mmpt2`, y vídeo MP4 a `.mmpt5`
//! (códec propio GSBV; ver [`video`]).
//!
//! Único lugar donde viven formatos ajenos. El motor y la app solo leen y escriben `.mmpt2` y `.mmpt5`.
//! Es una biblioteca (la usa Stone para convertir en Ajustes) y un binario de línea de comandos
//! (`src/main.rs`), que además exporta a MP3 con LAME del sistema. La exportación no está en la biblioteca.

pub mod con_perdida;
pub mod etiquetas;
pub mod importa;
pub mod mmpt;
pub mod video;

use importa::{flac, wav};
pub use mmpt::reescribe_ficha;
use mmpt::{write_mmpt2, Ficha};

/// Convierte el contenido de un archivo de audio (cualquier formato soportado) a `.mmpt2`.
///
/// El formato se reconoce por el contenido (cabecera RIFF, fLaC, o Symphonia para MP3/AAC/Vorbis).
/// `extension` solo sirve de pista, y `titulo` es el de reserva si el archivo no trae etiquetas.
/// Las etiquetas, la portada y la letra de la fuente pasan al `.mmpt2` (`TAGS`, `PICT`, `LYRC`).
/// Nunca entra en pánico con datos dañados: devuelve `Err`.
pub fn a_mmpt2(data: &[u8], extension: &str, titulo: &str) -> Result<Vec<u8>, String> {
    let ext = extension.to_ascii_lowercase();
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        let pcm = wav::decode(data).map_err(|e| format!("WAV: {e}"))?;
        let ficha = Ficha::con_extras(titulo, "WAV (PCM), sin pérdida".into(), etiquetas::Extras::default());
        return write_mmpt2(&pcm, &ficha);
    }
    if data.starts_with(b"fLaC") {
        let pcm = flac::decode(data).map_err(|e| format!("FLAC: {e}"))?;
        let ficha = Ficha::con_extras(titulo, "FLAC, sin pérdida".into(), etiquetas::leer(data, "flac"));
        return write_mmpt2(&pcm, &ficha);
    }
    let origen = match ext.as_str() {
        "m4a" | "mp4" | "aac" | "m4b" => "AAC (MP4/M4A), con pérdida",
        "mp3" => "MP3, con pérdida",
        "ogg" | "oga" => "Vorbis (Ogg), con pérdida",
        _ => "audio con pérdida",
    };
    let pcm = con_perdida::decodifica_bytes(data.to_vec(), &ext)?;
    let ficha = Ficha::con_extras(titulo, format!("{origen}; decodificado a PCM de 24 bits"), etiquetas::leer(data, &ext));
    write_mmpt2(&pcm, &ficha)
}

/// Completa la ficha de un `.mmpt2` ya convertido con las etiquetas, la portada y la letra de su fuente, sin volver a
/// decodificar ni codificar el audio (solo se leen los metadatos de la fuente). `titulo` es el de reserva.
/// El resultado lleva la marca [`etiquetas::MARCA_FUENTE`], así que no hace falta repetirlo.
pub fn completa_ficha(mmpt2: &[u8], fuente: &[u8], extension: &str, titulo: &str) -> Result<Vec<u8>, String> {
    let extras = etiquetas::leer(fuente, &extension.to_ascii_lowercase());
    reescribe_ficha(mmpt2, &Ficha::con_extras(titulo, String::new(), extras))
}
