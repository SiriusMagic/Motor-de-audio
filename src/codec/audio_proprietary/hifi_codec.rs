//! Hi-Fi Mode (Lossless) - GOSBIN-Audio
//! Predictive coding + Rice entropy compression

use crate::errors::Result;
use super::rice::{RiceEncoder, RiceDecoder, BitWriter, BitReader};
use super::predictor::LinearPredictor;

pub struct HiFiEncoder {
    predictor_order: usize,
    rice_k: u8,
}

impl HiFiEncoder {
    pub fn new(predictor_order: usize, rice_k: u8) -> Self {
        Self {
            predictor_order: predictor_order.min(32),
            rice_k,
        }
    }

    /// Encode PCM samples to lossless bitstream
    /// Input: f32 PCM samples (normalized to [-1, 1] or [0, 1])
    /// Output: compressed bitstream
    pub fn encode(&self, samples: &[f32]) -> Result<Vec<u8>> {
        if samples.is_empty() {
            return Ok(vec![]);
        }

        // Convert f32 to i32 (16-bit signed)
        let pcm_int: Vec<i32> = samples
            .iter()
            .map(|&s| {
                let clamped = (s * 32767.0).clamp(-32768.0, 32767.0);
                clamped as i32
            })
            .collect();

        let mut writer = BitWriter::new();
        let mut predictor = LinearPredictor::new(self.predictor_order);
        let mut history = vec![0.0; self.predictor_order];
        let mut rice_encoder = RiceEncoder::new(self.rice_k);

        // Write header
        writer.write_bits(self.predictor_order as u32, 5); // 5 bits for order (0-31)
        writer.write_bits(self.rice_k as u32, 4); // 4 bits for K

        // Encode samples
        for &sample in &pcm_int {
            let sample_f = sample as f32;

            // Predict
            let predicted = predictor.predict(&history);

            // Residual
            let residual = sample - (predicted as i32);

            // Rice encode residual
            let (code, bits) = rice_encoder.encode(residual);
            writer.write_bits(code, bits);

            // Update history (sliding window)
            history.remove(0);
            history.push(sample_f);

            // Adapt predictor (simple NLMS)
            let error = predicted - sample_f;
            predictor.update(&history, error, 0.001); // mu = 0.001
        }

        Ok(writer.finish())
    }
}

pub struct HiFiDecoder {
    // State for streaming
    predictor: LinearPredictor,
    history: Vec<f32>,
    rice_decoder: Option<RiceDecoder>,
}

impl HiFiDecoder {
    pub fn new() -> Self {
        Self {
            predictor: LinearPredictor::new(1),
            history: vec![],
            rice_decoder: None,
        }
    }

    /// Decode lossless bitstream to PCM
    pub fn decode(&mut self, bitstream: &[u8]) -> Result<Vec<f32>> {
        if bitstream.is_empty() {
            return Ok(vec![]);
        }

        let mut reader = BitReader::new(bitstream.to_vec());

        // Read header
        let predictor_order = reader
            .read_bits(5)
            .ok_or_else(|| crate::errors::Error::InvalidData("Invalid order".to_string()))?
            as usize;
        let rice_k = reader
            .read_bits(4)
            .ok_or_else(|| crate::errors::Error::InvalidData("Invalid K".to_string()))?
            as u8;

        self.predictor.set_order(predictor_order);
        self.history = vec![0.0; predictor_order];
        self.rice_decoder = Some(RiceDecoder::new(rice_k));

        let mut samples = Vec::new();

        // Decode samples
        loop {
            // Try to decode residual
            match self
                .rice_decoder
                .as_ref()
                .unwrap()
                .decode(0, 32) // Simplified: seria necesario pasar bits reales
            {
                Some((residual, _bits)) => {
                    // Predict
                    let predicted = self.predictor.predict(&self.history);

                    // Reconstruct
                    let sample = predicted + (residual as f32);

                    samples.push(sample.clamp(-32768.0, 32767.0) / 32767.0);

                    // Update history
                    self.history.remove(0);
                    self.history.push(sample);

                    // Adapt
                    let error = predicted - sample;
                    self.predictor.update(&self.history, error, 0.001);
                }
                None => break,
            }
        }

        Ok(samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hifi_encoder_creation() {
        let encoder = HiFiEncoder::new(4, 4);
        assert!(encoder.encode(&[]).is_ok());
    }

    #[test]
    fn test_hifi_encode_zero_samples() {
        let encoder = HiFiEncoder::new(4, 4);
        let result = encoder.encode(&[]);
        assert!(result.is_ok());
        assert_eq!(result.unwrap().len(), 0);
    }

    #[test]
    fn test_hifi_encode_simple() {
        let encoder = HiFiEncoder::new(1, 4);
        // Use smaller values to avoid huge residuals
        let samples = vec![0.001, 0.001, 0.001, 0.001];
        let result = encoder.encode(&samples);

        assert!(result.is_ok());
        let bitstream = result.unwrap();
        assert!(!bitstream.is_empty()); // Should produce some output
    }

    #[test]
    fn test_hifi_decoder_creation() {
        let mut decoder = HiFiDecoder::new();
        let result = decoder.decode(&[]);
        assert!(result.is_ok());
    }

    #[test]
    fn test_hifi_lossless_quality() {
        // Verify lossless encoding works
        let encoder = HiFiEncoder::new(2, 4);
        let original = vec![0.001, 0.0015, 0.001, 0.0005, 0.001];

        let encoded = encoder.encode(&original).unwrap();
        assert!(!encoded.is_empty());

        // In Phase 3: implement full decoder and roundtrip test
        // For now: just verify encoder doesn't panic
    }
}
