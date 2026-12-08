//! Lossy compression for Balanced quality

/// Psychoacoustic quantizer for lossy compression
pub struct PsychoacousticQuantizer {
    /// Quantization bits (10-14 for Balanced)
    bits: u8,
    /// Masking threshold (0.0-1.0)
    masking_threshold: f32,
}

impl PsychoacousticQuantizer {
    /// Create new psychoacoustic quantizer
    pub fn new(bits: u8, masking_threshold: f32) -> Self {
        Self {
            bits: bits.clamp(10, 14),
            masking_threshold: masking_threshold.clamp(0.0, 1.0),
        }
    }

    /// Analyze signal energy for masking
    pub fn analyze_masking(samples: &[i32]) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }

        let energy: i64 = samples.iter().map(|s| (*s as i64).pow(2)).sum();
        let rms = ((energy as f32 / samples.len() as f32).sqrt()).abs();
        (rms / 32768.0).min(1.0).max(0.0)
    }

    /// Quantize sample with psychoacoustic masking
    pub fn quantize(&self, sample: i32, masking: f32) -> i32 {
        // Adjust quantization based on masking (lower precision in masked regions)
        let effective_bits = if masking > 0.5 {
            (self.bits as f32 * (1.0 - masking * 0.3)).max(8.0) as u8
        } else {
            self.bits
        };

        let scale = (1i32 << effective_bits) as f32 / 2.0;
        ((sample as f32 / scale).round() * scale) as i32
    }

    /// Dequantize sample
    pub fn dequantize(&self, value: i32) -> i32 {
        value
    }

    /// Get bitrate for frame
    pub fn target_bitrate_kbps(&self, duration_sec: f32) -> u32 {
        // Balanced: 192kbps
        ((192.0 * duration_sec) as u32).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_psychoacoustic_quantizer() {
        let q = PsychoacousticQuantizer::new(12, 0.5);
        assert_eq!(q.bits, 12);
    }

    #[test]
    fn test_analyze_masking() {
        let samples = vec![1000, 2000, -1500, 1800];
        let masking = PsychoacousticQuantizer::analyze_masking(&samples);
        assert!(masking >= 0.0 && masking <= 1.0);
    }
}
