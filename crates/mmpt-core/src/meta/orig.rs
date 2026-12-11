//! Bloque `ORIG`: de dónde vino la fuente (no crítico). Texto UTF-8, por ejemplo
//! «AAC (M4A), con pérdida; decodificado a PCM de 24 bits».

use super::{MetaError, Result};

pub fn encode(texto: &str) -> Vec<u8> {
    texto.as_bytes().to_vec()
}

pub fn decode(data: &[u8]) -> Result<String> {
    std::str::from_utf8(data).map(str::to_owned).map_err(|_| MetaError::BadUtf8)
}
