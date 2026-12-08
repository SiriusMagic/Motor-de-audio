//! Quantization for lossy compression

use crate::Sample;

/// Audio quantizer for perceptual coding
pub struct Quantizer {
    /// Quantization bits (8-16)
    bits: u8,
}

impl Quantizer {
    /// Create quantizer with bit depth
    pub fn new(bits: u8) -> Self {
        assert!(bits >= 8 && bits <= 16);
        Self { bits }
    }

    /// Quantize sample to specified bit depth
    pub fn quantize(&self, sample: Sample) -> i32 {
        let scale = (1 << self.bits) as f32 / 2.0;
        (sample * scale).clamp(-scale, scale - 1.0) as i32
    }

    /// Dequantize back to float
    pub fn dequantize(&self, value: i32) -> Sample {
        let scale = (1 << self.bits) as f32 / 2.0;
        value as Sample / scale
    }

    /// Get bit depth
    pub fn bits(&self) -> u8 {
        self.bits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_quantizer_roundtrip() {
        let q = Quantizer::new(16);
        let sample = 0.5;
        let quantized = q.quantize(sample);
        let dequantized = q.dequantize(quantized);
        assert!((dequantized - sample).abs() < 0.001);
    }
}
