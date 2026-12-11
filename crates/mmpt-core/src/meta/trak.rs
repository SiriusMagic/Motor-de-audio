//! Bloque `TRAK`: descripción de una pista (crítico).
//!
//! Formato fijo de 11 bytes: tipo · códec · canales · Hz (u32) · bits · idioma (3 letras ASCII).

use super::{MetaError, Reader, Result};

/// Longitud del bloque TRAK.
pub const LEN: usize = 11;
/// Tipo de pista: audio.
pub const KIND_AUDIO: u8 = 1;
/// Códec: GSBI (sin pérdida, propio).
pub const CODEC_GSBI: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trak {
    pub kind: u8,
    pub codec: u8,
    pub channels: u8,
    pub sample_rate: u32,
    pub bits: u8,
    pub lang: [u8; 3],
}

impl Trak {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(LEN);
        out.push(self.kind);
        out.push(self.codec);
        out.push(self.channels);
        out.extend_from_slice(&self.sample_rate.to_le_bytes());
        out.push(self.bits);
        out.extend_from_slice(&self.lang);
        out
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() != LEN {
            return Err(MetaError::Bad("longitud de TRAK"));
        }
        let mut r = Reader::new(data);
        let kind = r.u8()?;
        let codec = r.u8()?;
        let channels = r.u8()?;
        let sample_rate = r.u32()?;
        let bits = r.u8()?;
        let l = r.take(3)?;
        if channels == 0 || channels > 8 {
            return Err(MetaError::Bad("canales"));
        }
        if sample_rate == 0 {
            return Err(MetaError::Bad("tasa de muestreo cero"));
        }
        Ok(Trak { kind, codec, channels, sample_rate, bits, lang: [l[0], l[1], l[2]] })
    }
}
