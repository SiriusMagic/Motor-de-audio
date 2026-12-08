//! MPT4.5 Decoder - converts MPT4.5 bitstream to PCM audio

use crate::{Config, Sample};

/// Decoder for MPT4.5 codec
pub struct Decoder {
    config: Config,
    buffer: Vec<Sample>,
}

impl Decoder {
    /// Create new decoder with configuration
    pub fn new(config: Config) -> Self {
        Self {
            config,
            buffer: Vec::with_capacity(config.buffer_size * config.channels as usize),
        }
    }

    /// Decode MPT4.5 bitstream to PCM samples
    pub fn decode(&mut self, bitstream: &[u8]) -> Vec<Sample> {
        self.buffer.clear();

        if bitstream.len() < 4 {
            return Vec::new();
        }

        // Identify format marker
        match &bitstream[0..4] {
            b"CINE" => self.decode_cinema(bitstream),
            b"BALN" => self.decode_balanced(bitstream),
            b"ECOO" => self.decode_eco(bitstream),
            _ => Vec::new(),
        }
    }

    fn decode_cinema(&mut self, _bitstream: &[u8]) -> Vec<Sample> {
        self.buffer.clone()
    }

    fn decode_balanced(&mut self, _bitstream: &[u8]) -> Vec<Sample> {
        self.buffer.clone()
    }

    fn decode_eco(&mut self, _bitstream: &[u8]) -> Vec<Sample> {
        self.buffer.clone()
    }

    /// Get current configuration
    pub fn config(&self) -> &Config {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decoder_creation() {
        let cfg = Config::default();
        let decoder = Decoder::new(cfg);
        assert_eq!(decoder.config().channels, 2);
    }
}
