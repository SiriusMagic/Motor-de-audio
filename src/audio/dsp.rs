//! Digital Signal Processing filters and utilities

use crate::Sample;

/// Simple low-pass filter
pub struct LowPassFilter {
    cutoff: f32,
    buffer: f32,
}

impl LowPassFilter {
    /// Create filter with cutoff frequency (normalized 0-1)
    pub fn new(cutoff: f32) -> Self {
        Self {
            cutoff: cutoff.clamp(0.0, 1.0),
            buffer: 0.0,
        }
    }

    /// Process sample
    pub fn process(&mut self, sample: Sample) -> Sample {
        self.buffer = sample * self.cutoff + self.buffer * (1.0 - self.cutoff);
        self.buffer
    }

    /// Process buffer in-place
    pub fn process_buffer(&mut self, samples: &mut [Sample]) {
        for sample in samples {
            *sample = self.process(*sample);
        }
    }
}

/// Normalize audio to -1..1 range
pub fn normalize(samples: &mut [Sample]) {
    let max = samples.iter().map(|s| s.abs()).fold(0.0, f32::max);
    if max > 0.0 {
        for s in samples {
            *s /= max;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lpf_creation() {
        let _lpf = LowPassFilter::new(0.5);
    }
}
