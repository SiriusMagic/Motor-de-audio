//! Audio resampling engine

use crate::Sample;

/// Audio resampler (linear interpolation)
pub struct Resampler {
    /// Input sample rate
    input_rate: u32,
    /// Output sample rate
    output_rate: u32,
    /// Ratio
    ratio: f32,
    /// Current phase
    phase: f32,
}

impl Resampler {
    /// Create new resampler
    pub fn new(input_rate: u32, output_rate: u32) -> Self {
        Self {
            input_rate,
            output_rate,
            ratio: output_rate as f32 / input_rate as f32,
            phase: 0.0,
        }
    }

    /// Resample buffer
    pub fn resample(&mut self, input: &[Sample]) -> Vec<Sample> {
        let mut output = Vec::new();

        while (self.phase as usize) < input.len() {
            let idx = self.phase as usize;

            if idx + 1 < input.len() {
                // Linear interpolation
                let frac = self.phase - idx as f32;
                let sample = input[idx] * (1.0 - frac) + input[idx + 1] * frac;
                output.push(sample);
            } else {
                output.push(input[idx]);
            }

            self.phase += self.ratio;
        }

        self.phase -= input.len() as f32;
        output
    }

    /// Get ratio
    pub fn ratio(&self) -> f32 {
        self.ratio
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resampler_creation() {
        let _r = Resampler::new(44100, 48000);
    }
}
