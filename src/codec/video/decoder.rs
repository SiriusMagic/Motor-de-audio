//! GOSBIN-Video Decoder
//! Convierte bitstream comprimido MMPT5 en raw video frames

use crate::errors::Result;

/// Decoder de video GOSBIN
pub struct GosbinVideoDecoder {
    width: u32,
    height: u32,
}

impl GosbinVideoDecoder {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Decodificar I-Frame
    pub fn decode_iframe(&self, _bitstream: &[u8]) -> Result<Vec<u8>> {
        // Placeholder: implementar en Fase 1b
        Ok(vec![0; (self.width * self.height) as usize * 3])
    }

    /// Decodificar P-Frame
    pub fn decode_pframe(&self, _bitstream: &[u8], _reference_frame: &[u8]) -> Result<Vec<u8>> {
        // Placeholder: implementar en Fase 2
        Ok(vec![0; (self.width * self.height) as usize * 3])
    }
}
