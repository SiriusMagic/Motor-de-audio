//! ECO Mode (Ultra-Low Bitrate CELP-like) - GOSBIN-Audio
//! 48-64 kbps @ 22kHz mono - ultra-aggressive compression

use crate::codec::audio_proprietary::predictor::LinearPredictor;
use crate::codec::audio_proprietary::rice::{RiceEncoder, RiceDecoder, BitWriter, BitReader};

pub const ECO_FRAME_SIZE: usize = 160; // 20ms @ 22kHz (small frames)
pub const ECO_BITRATE_KBPS: usize = 64;
pub const ECO_CODEBOOK_SIZE: usize = 128; // Fixed codebook for residuals

/// ECO encoder: CELP-like @ 48-64kbps
pub struct EcoEncoder {
    predictor: LinearPredictor,
    rice: RiceEncoder,
    codebook: Vec<i32>,
    history: Vec<f32>,
}

impl EcoEncoder {
    pub fn new() -> Self {
        Self {
            predictor: LinearPredictor::new(4), // 4-tap predictor (super aggressive)
            rice: RiceEncoder::new(3), // K=3 for tiny residuals
            codebook: Self::create_fixed_codebook(),
            history: vec![0.0; 4], // Keep 4-sample history
        }
    }

    /// Create fixed codebook (simple pulse trains)
    fn create_fixed_codebook() -> Vec<i32> {
        let mut codebook = vec![0i32; ECO_CODEBOOK_SIZE];

        // Simple patterns: silence, single pulse, alternating pulses
        for i in 0..ECO_CODEBOOK_SIZE {
            match i {
                0 => codebook[i] = 0, // Silence
                1..=32 => codebook[i] = 1000, // Pulse @ different positions
                33..=64 => codebook[i] = -1000, // Negative pulse
                65..=96 => codebook[i] = 500, // Half pulse
                _ => codebook[i] = i as i32 * 10, // Ramp
            }
        }

        codebook
    }

    /// Encode frame: f32 PCM → ultra-compressed bitstream
    pub fn encode(&mut self, pcm_frame: &[f32]) -> (Vec<u8>, usize) {
        if pcm_frame.len() != ECO_FRAME_SIZE {
            return (vec![], 0);
        }

        let mut bw = BitWriter::new();

        // Frame header: energy level (3 bits) + predictor order (2 bits)
        let energy_level = Self::compute_energy_level(pcm_frame);
        bw.write_bits(energy_level, 3);
        bw.write_bits(3, 2); // Order 4 predictor

        // Predict and encode residuals
        for &sample_f32 in pcm_frame {
            let sample = (sample_f32 * 1000.0) as i32;

            // Predict from history
            let prediction = self.predictor.predict(&self.history) as i32;
            let residual = sample - prediction;

            // Find best codebook match
            let codebook_idx = Self::find_best_codebook(&self.codebook, residual);
            bw.write_bits(codebook_idx as u32, 7); // 7 bits for 128 entries

            // Update history and predictor
            self.history.remove(0);
            self.history.push(sample_f32);

            let error = (sample as f32) - prediction as f32;
            self.predictor.update(&self.history, error, 0.001); // NLMS update
        }

        let compressed = bw.finish();
        let num_bits = compressed.len() * 8;
        (compressed, num_bits)
    }

    /// Compute energy level (3-bit quantized)
    fn compute_energy_level(samples: &[f32]) -> u32 {
        let energy: f32 = samples.iter().map(|s| s * s).sum::<f32>() / (samples.len() as f32);
        let energy_db = 20.0 * energy.sqrt().log10().max(-80.0);

        ((energy_db + 80.0) / 20.0).clamp(0.0, 7.0) as u32
    }

    /// Find closest codebook entry
    fn find_best_codebook(codebook: &[i32], target: i32) -> u8 {
        let mut best_idx = 0;
        let mut best_error = i32::MAX;

        for (i, &entry) in codebook.iter().enumerate().take(128) {
            let error = (entry - target).abs();
            if error < best_error {
                best_error = error;
                best_idx = i;
            }
        }

        best_idx as u8
    }
}

pub struct EcoDecoder {
    predictor: LinearPredictor,
    codebook: Vec<i32>,
    history: Vec<f32>,
}

impl EcoDecoder {
    pub fn new() -> Self {
        Self {
            predictor: LinearPredictor::new(4),
            codebook: EcoEncoder::create_fixed_codebook(),
            history: vec![0.0; 4],
        }
    }

    /// Decode frame: bitstream → f32 PCM
    pub fn decode(&mut self, compressed: &[u8]) -> Vec<f32> {
        let mut br = BitReader::new(compressed.to_vec());

        let _energy = br.read_bits(3).unwrap_or(0);
        let _order = br.read_bits(2).unwrap_or(0);

        let mut output = Vec::new();

        for _ in 0..ECO_FRAME_SIZE {
            let prediction = self.predictor.predict(&self.history) as i32;

            // Read codebook index
            let codebook_idx = br.read_bits(7).unwrap_or(0) as usize;
            let residual = if codebook_idx < self.codebook.len() {
                self.codebook[codebook_idx]
            } else {
                0
            };

            let sample_i32 = prediction + residual;
            let sample_f32 = (sample_i32 as f32) / 1000.0;

            output.push(sample_f32);

            // Update history and predictor
            self.history.remove(0);
            self.history.push(sample_f32);

            let error = (sample_i32 as f32) - prediction as f32;
            self.predictor.update(&self.history, error, 0.001);
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eco_encoder_creation() {
        let _encoder = EcoEncoder::new();
    }

    #[test]
    fn test_eco_decoder_creation() {
        let _decoder = EcoDecoder::new();
    }

    #[test]
    fn test_eco_encode_simple() {
        let mut encoder = EcoEncoder::new();
        let pcm = vec![0.05f32; ECO_FRAME_SIZE];

        let (compressed, num_bits) = encoder.encode(&pcm);

        assert!(!compressed.is_empty());
        assert!(num_bits > 0);
        // 7 bits per sample (codebook) + 5-bit header = 160*7+5 = 1125 bits
        assert!(num_bits < 2000);
    }

    #[test]
    fn test_eco_roundtrip() {
        let mut encoder = EcoEncoder::new();
        let mut decoder = EcoDecoder::new();

        let pcm_in = vec![0.05f32; ECO_FRAME_SIZE];
        let (compressed, _) = encoder.encode(&pcm_in);
        let pcm_out = decoder.decode(&compressed);

        assert_eq!(pcm_out.len(), ECO_FRAME_SIZE);
        assert!(pcm_out.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn test_eco_energy_level() {
        let silent = vec![0.0f32; 160];
        let loud = vec![0.5f32; 160];

        let energy_silent = EcoEncoder::compute_energy_level(&silent);
        let energy_loud = EcoEncoder::compute_energy_level(&loud);

        assert!(energy_loud > energy_silent);
    }

    #[test]
    fn test_eco_codebook() {
        let codebook = EcoEncoder::create_fixed_codebook();
        assert_eq!(codebook.len(), 128);
    }
}

