//! Ultra-low bitrate quantizer for battery optimization

/// Ultra-aggressive quantizer for battery-critical scenarios
pub struct EcoBatteryQuantizer {
    /// Ultra-low bitrate mode (6-8 bits)
    bits: u8,
    /// Downsampling factor (2-4x)
    downsample_factor: u8,
}

impl EcoBatteryQuantizer {
    /// Create eco battery quantizer
    pub fn new(bits: u8, downsample_factor: u8) -> Self {
        Self {
            bits: bits.clamp(6, 8),
            downsample_factor: downsample_factor.clamp(1, 4),
        }
    }

    /// Downsample audio by factor
    pub fn downsample(samples: &[i32], factor: u8) -> Vec<i32> {
        if factor <= 1 {
            return samples.to_vec();
        }
        samples
            .chunks(factor as usize)
            .map(|chunk| chunk[0])  // Take first sample from each chunk
            .collect()
    }

    /// Upsample audio back to original rate
    pub fn upsample(samples: &[i32], factor: u8) -> Vec<i32> {
        if factor <= 1 {
            return samples.to_vec();
        }
        let mut output = Vec::new();
        for &sample in samples {
            output.push(sample);
            for _ in 1..factor {
                output.push(sample);  // Repeat sample
            }
        }
        output
    }

    /// Aggressive quantization for ultra-low bitrate
    pub fn quantize(&self, sample: i32) -> i32 {
        let scale = (1i32 << self.bits) as f32 / 2.0;
        ((sample as f32 / scale).round() * scale) as i32
    }

    /// Target bitrate for EcoBattery (32-64 kbps)
    pub fn target_bitrate_kbps(&self, duration_sec: f32) -> u32 {
        ((48.0 * duration_sec) as u32).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eco_quantizer() {
        let q = EcoBatteryQuantizer::new(8, 2);
        assert_eq!(q.bits, 8);
        assert_eq!(q.downsample_factor, 2);
    }

    #[test]
    fn test_downsample_upsample() {
        let samples = vec![100, 200, 300, 400, 500, 600];
        let downsampled = EcoBatteryQuantizer::downsample(&samples, 2);
        assert_eq!(downsampled.len(), 3);

        let upsampled = EcoBatteryQuantizer::upsample(&downsampled, 2);
        assert_eq!(upsampled.len(), 6);
    }
}
