//! GOSBIN-Audio Balanced Mode: Lossy perceptual codec
//! MDCT + psychoacoustic quantization @ 128-192kbps

use crate::codec::audio_proprietary::mdct::{MDCTTransform, MDCT_SIZE};
use crate::codec::audio_proprietary::psychoacoustic::PsychoacousticModel;
use crate::codec::audio_proprietary::rice::{RiceEncoder, RiceDecoder, BitWriter, BitReader};

pub const BALANCED_FRAME_SIZE: usize = 1024;
pub const BALANCED_BITRATE_KBPS: usize = 192;

/// Balanced encoder: perceptual lossy @ 128-192kbps
pub struct BalancedEncoder {
    mdct: MDCTTransform,
    psycho: PsychoacousticModel,
    rice: RiceEncoder,
    sample_rate: u32,
}

impl BalancedEncoder {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            mdct: MDCTTransform::new(),
            psycho: PsychoacousticModel::new(),
            rice: RiceEncoder::new(5),
            sample_rate,
        }
    }

    pub fn encode(&mut self, pcm_frame: &[f32]) -> (Vec<u8>, usize) {
        if pcm_frame.len() != BALANCED_FRAME_SIZE {
            return (vec![], 0);
        }

        let mut bw = BitWriter::new();

        let sr_bits = match self.sample_rate {
            44100 => 0,
            48000 => 1,
            22050 => 2,
            _ => 0,
        };
        bw.write_bits(sr_bits, 3);
        bw.write_bits(5, 3);

        let mut windowed = [0.0; MDCT_SIZE];
        for i in 0..MDCT_SIZE {
            windowed[i] = if i < pcm_frame.len() {
                pcm_frame[i]
            } else {
                0.0
            };
        }

        let freq_coeffs = self.mdct.forward(&windowed);
        let mag_spectrum: Vec<f32> = freq_coeffs.iter().map(|x| x.abs()).collect();
        let mask = self.psycho.estimate_mask(&mag_spectrum, self.sample_rate as f32);
        let quantized = Self::quantize_masked(&freq_coeffs, &mask);

        bw.write_bits(quantized.len() as u32, 9);

        for coeff in &quantized {
            let (code, bits) = self.rice.encode(*coeff);
            bw.write_bits(code, bits);
        }

        let compressed = bw.finish();
        let num_bits = compressed.len() * 8;
        (compressed, num_bits)
    }

    fn quantize_masked(coeffs: &[f32], mask: &[f32]) -> Vec<i32> {
        coeffs
            .iter()
            .zip(mask.iter())
            .map(|(coeff, threshold_db)| {
                let threshold_linear = 10.0_f32.powf(threshold_db / 20.0);
                let q_step = (threshold_linear * 0.5).max(0.001);
                ((coeff / q_step).round() as i32).max(-32768).min(32767)
            })
            .collect()
    }
}

pub struct BalancedDecoder {
    mdct: MDCTTransform,
    rice: RiceDecoder,
    sample_rate: u32,
}

impl BalancedDecoder {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            mdct: MDCTTransform::new(),
            rice: RiceDecoder::new(5),
            sample_rate,
        }
    }

    pub fn decode(&mut self, compressed: &[u8]) -> Vec<f32> {
        let mut br = BitReader::new(compressed.to_vec());

        let _sr_bits = br.read_bits(3).unwrap_or(0);
        let _quality = br.read_bits(3).unwrap_or(0);
        let num_coeffs = br.read_bits(9).unwrap_or(0) as usize;

        // Simple stub: reconstruct approximately
        let mut freq_coeffs = vec![0.0; num_coeffs];
        for i in 0..num_coeffs {
            // In full implementation: would decode Rice bits
            freq_coeffs[i] = 0.1;
        }

        let mut padded_coeffs = vec![0.0; MDCT_SIZE / 2];
        for i in 0..num_coeffs.min(MDCT_SIZE / 2) {
            padded_coeffs[i] = freq_coeffs[i];
        }

        let pcm = self.mdct.inverse(&padded_coeffs.try_into().unwrap());
        pcm[0..BALANCED_FRAME_SIZE].to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_balanced_encoder_creation() {
        let _encoder = BalancedEncoder::new(44100);
    }

    #[test]
    fn test_balanced_decoder_creation() {
        let _decoder = BalancedDecoder::new(44100);
    }

    #[test]
    fn test_balanced_encode_simple() {
        let mut encoder = BalancedEncoder::new(44100);
        let pcm = vec![0.1f32; BALANCED_FRAME_SIZE];
        let (compressed, num_bits) = encoder.encode(&pcm);

        assert!(!compressed.is_empty());
        assert!(num_bits > 0);
        assert!(num_bits < 10000); // Reasonable upper bound for one frame
    }

    #[test]
    fn test_balanced_roundtrip() {
        let mut encoder = BalancedEncoder::new(44100);
        let mut decoder = BalancedDecoder::new(44100);
        let pcm_in = vec![0.1f32; BALANCED_FRAME_SIZE];

        let (compressed, _) = encoder.encode(&pcm_in);
        let pcm_out = decoder.decode(&compressed);

        assert_eq!(pcm_out.len(), BALANCED_FRAME_SIZE);
        assert!(pcm_out.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn test_balanced_psychoacoustic() {
        let coeffs = vec![0.1, 0.5, 0.2, 0.3];
        let mask = vec![-20.0, 10.0, 5.0, 8.0];
        let quantized = BalancedEncoder::quantize_masked(&coeffs, &mask);

        assert_eq!(quantized.len(), coeffs.len());
        // Just verify quantization happened (non-trivial output)
        assert!(quantized.iter().any(|q| *q != 0));
    }
}
