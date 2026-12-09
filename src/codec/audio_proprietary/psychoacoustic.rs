//! Psychoacoustic masking model for GOSBIN-Audio Balanced mode
//! Estimates which frequencies are audible and which are masked

use std::f32::consts::PI;

/// Absolute hearing threshold (quiet): ITU-R BS.1770 curves
/// Returns dB SPL @ each frequency
pub struct AbsoluteThreshold;

impl AbsoluteThreshold {
    /// Quiet threshold in dB SPL for given frequency (Hz)
    /// ISO 226 equal-loudness contour @ 40dB
    pub fn threshold(freq_hz: f32) -> f32 {
        if freq_hz < 20.0 || freq_hz > 20000.0 {
            100.0 // Outside hearing range
        } else {
            let f = freq_hz;
            let f_sq = f * f;

            // Simplified ISO 226 @ 40dB contour
            let r_a = (12194.2 * f_sq * f_sq)
                / ((f_sq + 20.6 * f_sq)
                    * (f_sq + 107.65 * f_sq + 737862.0)
                        .sqrt()
                    * (f_sq + 12194.2 * f_sq).sqrt());

            20.0 * r_a.log10() + 2.0 // dB SPL
        }
    }
}

/// Frequency masking: loud signal masks nearby quiet signals
pub struct FrequencyMasking;

impl FrequencyMasking {
    pub fn masking_threshold(masker_freq: f32, masker_level: f32, probe_freq: f32) -> f32 {
        let freq_ratio = probe_freq / masker_freq;

        if freq_ratio < 0.5 || freq_ratio > 2.0 {
            masker_level - 24.0
        } else {
            let bandwidth = FrequencyMasking::critical_bandwidth(masker_freq);
            let distance = (probe_freq - masker_freq).abs() / bandwidth;
            let mask_reduction = 25.0 * distance.powi(2);
            (masker_level + 1.0) - mask_reduction.min(40.0)
        }
    }

    fn critical_bandwidth(freq_hz: f32) -> f32 {
        25.0 + 75.0 * (1.0 + 1.4 * (freq_hz / 1000.0).powi(2)).sqrt()
    }
}

/// Temporal masking: loud sound masks quieter sounds nearby in time
pub struct TemporalMasking {
    /// Pre-masking: how far back (samples) can a masker affect?
    pub pre_masking_samples: usize,
    /// Post-masking: how far forward can a masker affect?
    pub post_masking_samples: usize,
}

impl TemporalMasking {
    pub fn new() -> Self {
        Self {
            pre_masking_samples: 256,  // ~6ms @ 44.1kHz
            post_masking_samples: 1024, // ~23ms @ 44.1kHz
        }
    }

    /// Masking threshold @ time caused by signal @ masker_time
    /// masker_level: dB SPL
    /// Returns: dB SPL threshold
    pub fn temporal_masking(
        &self,
        masker_time_samples: usize,
        masker_level: f32,
        probe_time_samples: usize,
    ) -> f32 {
        let time_diff = (probe_time_samples as i32 - masker_time_samples as i32).abs() as usize;

        if time_diff < self.pre_masking_samples {
            // Pre-masking: sharp decay backward
            let decay = (time_diff as f32) / (self.pre_masking_samples as f32);
            masker_level * (1.0 - 0.5 * decay)
        } else if time_diff < self.post_masking_samples {
            // Post-masking: exponential decay forward
            let decay = ((time_diff - self.pre_masking_samples) as f32)
                / (self.post_masking_samples as f32);
            masker_level * (-10.0 * decay).exp()
        } else {
            // No masking
            -100.0
        }
    }
}

/// Psychoacoustic model: combines absolute + frequency + temporal masking
pub struct PsychoacousticModel {
    abs_threshold: AbsoluteThreshold,
    freq_masking: FrequencyMasking,
    temporal_masking: TemporalMasking,
}

impl PsychoacousticModel {
    pub fn new() -> Self {
        Self {
            abs_threshold: AbsoluteThreshold,
            freq_masking: FrequencyMasking,
            temporal_masking: TemporalMasking::new(),
        }
    }

    /// Estimate audibility mask for a spectrum
    /// spectrum: frequency magnitudes (linear scale, not dB)
    /// sample_rate: Hz
    /// Returns: mask[k] = minimum dB SPL at bin k to be audible
    pub fn estimate_mask(&self, spectrum: &[f32], sample_rate: f32) -> Vec<f32> {
        let num_bins = spectrum.len();
        let mut mask = vec![0.0; num_bins];

        // Initialize with absolute threshold
        for k in 0..num_bins {
            let freq_hz = (k as f32 * sample_rate) / (2.0 * num_bins as f32);
            mask[k] = AbsoluteThreshold::threshold(freq_hz);
        }

        // Apply frequency masking from each peak
        for k in 0..num_bins {
            let freq_hz = (k as f32 * sample_rate) / (2.0 * num_bins as f32);
            let mag = spectrum[k];

            if mag > 0.0 {
                let level_db = 20.0 * mag.log10().max(-80.0); // Clip very quiet

                // This bin is a masker, apply masking to others
                for j in 0..num_bins {
                    let probe_freq = (j as f32 * sample_rate) / (2.0 * num_bins as f32);
                    let masking = FrequencyMasking::masking_threshold(freq_hz, level_db, probe_freq);
                    mask[j] = mask[j].max(masking);
                }
            }
        }

        mask
    }

    /// Estimate quantization noise floor based on mask
    /// Returns scaling factor: higher = more aggressive quantization (more noise, but < mask)
    pub fn estimate_qnoise_level(&self, mask: &[f32]) -> f32 {
        if mask.is_empty() {
            0.0
        } else {
            // Average masking threshold - use 70% of it (conservative)
            let avg_mask: f32 = mask.iter().sum::<f32>() / (mask.len() as f32);
            (avg_mask - 10.0).max(-40.0) // Keep reasonable bounds
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_absolute_threshold() {
        let t_1k = AbsoluteThreshold::threshold(1000.0);
        let t_100 = AbsoluteThreshold::threshold(100.0);
        let t_10k = AbsoluteThreshold::threshold(10000.0);

        assert!(t_1k.is_finite());
        assert!(t_100.is_finite());
        assert!(t_10k.is_finite());
    }

    #[test]
    fn test_frequency_masking() {
        // 1kHz masker @ 60dB should mask nearby frequencies
        let mask_1k_at_950 = FrequencyMasking::masking_threshold(1000.0, 60.0, 950.0);
        let mask_1k_at_5k = FrequencyMasking::masking_threshold(1000.0, 60.0, 5000.0);

        assert!(mask_1k_at_950 > 0.0); // Some masking nearby
        assert!(mask_1k_at_5k < mask_1k_at_950); // Less masking far away
    }

    #[test]
    fn test_temporal_masking() {
        let tm = TemporalMasking::new();

        // Masker @ time=1000, level=50dB
        let probe_at_1050 = tm.temporal_masking(1000, 50.0, 1050);
        let probe_at_2000 = tm.temporal_masking(1000, 50.0, 2000);

        assert!(probe_at_1050 > probe_at_2000); // Closer to masker = more masking
    }

    #[test]
    fn test_psychoacoustic_model() {
        let model = PsychoacousticModel::new();

        // Spectrum with one peak
        let mut spectrum = vec![0.0; 512];
        spectrum[100] = 0.5; // Peak at bin 100

        let mask = model.estimate_mask(&spectrum, 44100.0);

        assert_eq!(mask.len(), 512);
        assert!(mask.iter().all(|m| m.is_finite()));

        // Mask should be higher near peak
        assert!(mask[100] > mask[50]);
    }
}
