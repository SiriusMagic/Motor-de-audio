//! MPT4.5 Encoder - converts PCM audio to MPT4.5 bitstream

use crate::{Config, Quality, Sample};

/// Encoder for MPT4.5 codec
pub struct Encoder {
    config: Config,
    buffer: Vec<Sample>,
}

impl Encoder {
    /// Create new encoder with configuration
    pub fn new(config: Config) -> Self {
        Self {
            config,
            buffer: Vec::with_capacity(config.buffer_size * config.channels as usize),
        }
    }

    /// Encode PCM samples to MPT4.5 bitstream
    pub fn encode(&mut self, samples: &[Sample]) -> Vec<u8> {
        self.buffer.clear();
        self.buffer.extend_from_slice(samples);

        match self.config.quality {
            Quality::Cinema => self.encode_cinema(),
            Quality::Balanced => self.encode_balanced(),
            Quality::EcoBattery => self.encode_eco(),
        }
    }

    fn encode_cinema(&self) -> Vec<u8> {
        let mut output = Vec::new();
        output.push(b'C');
        output.push(b'I');
        output.push(b'N');
        output.push(b'E');
        output
    }

    fn encode_balanced(&self) -> Vec<u8> {
        let mut output = Vec::new();
        output.push(b'B');
        output.push(b'A');
        output.push(b'L');
        output.push(b'N');
        output
    }

    fn encode_eco(&self) -> Vec<u8> {
        let mut output = Vec::new();
        output.push(b'E');
        output.push(b'C');
        output.push(b'O');
        output.push(b'O');
        output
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
    fn test_encoder_creation() {
        let cfg = Config::default();
        let encoder = Encoder::new(cfg);
        assert_eq!(encoder.config().quality, Quality::Balanced);
    }
}
