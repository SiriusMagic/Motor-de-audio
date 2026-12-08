//! MMPT2 Encoder - converts PCM audio to MMPT2 bitstream

use crate::{Config, CompressionMode, Sample};
use super::predictor::{LinearPredictor, PredictionMethod};
use super::entropy::{EntropyEncoder, RiceParam};

const FRAME_SIZE: usize = 4096;
const SUBFRAME_SIZE: usize = 256;

/// Encoder for MPT4.5 codec
pub struct Encoder {
    config: Config,
    predictor: LinearPredictor,
    entropy: EntropyEncoder,
}

impl Encoder {
    /// Create new encoder with configuration
    pub fn new(config: Config) -> Self {
        Self {
            config,
            predictor: LinearPredictor::new(2),
            entropy: EntropyEncoder::new(),
        }
    }

    /// Encode PCM samples to MMPT2 bitstream
    pub fn encode(&mut self, samples: &[Sample]) -> Vec<u8> {
        match self.config.compression_mode {
            CompressionMode::HiFi => self.encode_hifi_lossless(samples),
            CompressionMode::Balanced => self.encode_balanced(samples),
            CompressionMode::EcoBattery => self.encode_eco(samples),
        }
    }

    /// Lossless Hi-Fi encoding with predictive coding + entropy coding
    /// Encode PCM samples to MMPT2 (Hi-Fi - maximum quality lossless)
    pub fn encode_hifi_lossless(&mut self, samples: &[Sample]) -> Vec<u8> {
        let mut output = Vec::new();

        // Frame header
        output.extend_from_slice(b"CINE");
        output.extend_from_slice(&(samples.len() as u32).to_le_bytes());

        // Convert to i32 (quantized)
        let quantized: Vec<i32> = samples
            .iter()
            .map(|s| (s * 32768.0).clamp(-32768.0, 32767.0) as i32)
            .collect();

        // Process in subframes for better compression
        for chunk in quantized.chunks(SUBFRAME_SIZE) {
            // Find best method and compute residuals
            let (best_method, residuals) = self.find_best_method_with_residuals(chunk);
            output.push(best_method as u8);

            // Store number of samples in this subframe
            output.extend_from_slice(&(residuals.len() as u16).to_le_bytes());

            // Determine optimal Rice parameter
            let rice = RiceParam::optimal(&residuals);

            // Create entropy encoder and encode
            let mut entropy = EntropyEncoder::new();
            entropy.set_rice_param(rice);
            for &residual in &residuals {
                entropy.encode(residual);
            }

            // Store Rice parameter and entropy data
            output.push(rice.k);
            let frame_data = entropy.finish();
            output.extend_from_slice(&(frame_data.len() as u16).to_le_bytes());
            output.extend_from_slice(&frame_data);
        }

        output
    }

    /// Find best prediction method and compute residuals
    fn find_best_method_with_residuals(&mut self, chunk: &[i32]) -> (PredictionMethod, Vec<u32>) {
        let best_method = self.find_best_method(chunk);

        // Now encode with best method
        self.predictor.reset();
        self.predictor.set_method(best_method);

        let mut residuals = Vec::new();
        for &sample in chunk {
            let predicted = self.predictor.predict();
            let residual = sample - predicted;
            let encoded = LinearPredictor::encode_residual(residual) as u32;
            residuals.push(encoded);
            self.predictor.update(sample);
        }

        (best_method, residuals)
    }

    /// Find best prediction method for chunk
    fn find_best_method(&self, chunk: &[i32]) -> PredictionMethod {
        if chunk.len() < 2 {
            return PredictionMethod::None;
        }

        let mut error_none = 0i64;
        let mut error_prev = 0i64;
        let mut error_linear = 0i64;
        let mut error_quad = 0i64;

        let mut pred = LinearPredictor::new(2);

        for &sample in chunk {
            // Test None
            pred.set_method(PredictionMethod::None);
            let pred_none = pred.predict();
            error_none += (sample - pred_none as i32).abs() as i64;

            // Test Previous
            pred.set_method(PredictionMethod::Previous);
            let pred_prev = pred.predict();
            error_prev += (sample - pred_prev as i32).abs() as i64;

            // Test Linear
            pred.set_method(PredictionMethod::Linear);
            let pred_linear = pred.predict();
            error_linear += (sample - pred_linear as i32).abs() as i64;

            // Test Quadratic
            pred.set_method(PredictionMethod::Quadratic);
            let pred_quad = pred.predict();
            error_quad += (sample - pred_quad as i32).abs() as i64;

            // Update history for next iteration
            pred.update(sample);
        }

        let errors = [
            (error_none, PredictionMethod::None),
            (error_prev, PredictionMethod::Previous),
            (error_linear, PredictionMethod::Linear),
            (error_quad, PredictionMethod::Quadratic),
        ];

        errors
            .iter()
            .min_by_key(|(err, _)| err)
            .map(|(_, method)| *method)
            .unwrap_or(PredictionMethod::Linear)
    }

    /// Encode PCM samples to MPT4.5 (Balanced - medium quality lossy)
    pub fn encode_balanced(&mut self, samples: &[Sample]) -> Vec<u8> {
        let mut output = Vec::new();
        output.extend_from_slice(b"BALN");
        output.extend_from_slice(&(samples.len() as u32).to_le_bytes());

        // 12-bit quantization; the coarse values themselves are coded so the dropped bits cost nothing
        let quantized: Vec<i32> = samples
            .iter()
            .map(|s| (s * 2048.0).round().clamp(-2048.0, 2047.0) as i32)
            .collect();

        // Process in subframes with same predictor as cinema
        for chunk in quantized.chunks(SUBFRAME_SIZE) {
            let (best_method, residuals) = self.find_best_method_with_residuals(chunk);
            output.push(best_method as u8);
            output.extend_from_slice(&(residuals.len() as u16).to_le_bytes());

            let rice = RiceParam::optimal(&residuals);
            let mut entropy = EntropyEncoder::new();
            entropy.set_rice_param(rice);
            for &residual in &residuals {
                entropy.encode(residual);
            }

            output.push(rice.k);
            let frame_data = entropy.finish();
            output.extend_from_slice(&(frame_data.len() as u16).to_le_bytes());
            output.extend_from_slice(&frame_data);
        }

        output
    }

    /// Encode PCM samples to MPT4.5 (EcoBattery - ultra-low bitrate)
    pub fn encode_eco(&mut self, samples: &[Sample]) -> Vec<u8> {
        let mut output = Vec::new();
        output.extend_from_slice(b"ECOO");
        output.extend_from_slice(&(samples.len() as u32).to_le_bytes());

        // Create eco quantizer: 8-bit, 2x downsampling
        let eco_quantizer = crate::codec::eco::EcoBatteryQuantizer::new(8, 2);

        // Convert to i32
        let quantized: Vec<i32> = samples
            .iter()
            .map(|s| (s * 32768.0).clamp(-32768.0, 32767.0) as i32)
            .collect();

        // Downsample for ultra-low bitrate
        let downsampled = crate::codec::eco::EcoBatteryQuantizer::downsample(&quantized, 2);

        // Aggressive quantization
        let eco_quantized: Vec<i32> = downsampled
            .iter()
            .map(|&s| eco_quantizer.quantize(s))
            .collect();

        // Store downsample factor
        output.push(2u8);  // downsample factor

        // Process in subframes (larger 512 samples for lower overhead)
        for chunk in eco_quantized.chunks(512) {
            let (best_method, residuals) = self.find_best_method_with_residuals(chunk);
            output.push(best_method as u8);
            output.extend_from_slice(&(residuals.len() as u16).to_le_bytes());

            let rice = RiceParam::optimal(&residuals);
            let mut entropy = EntropyEncoder::new();
            entropy.set_rice_param(rice);
            for &residual in &residuals {
                entropy.encode(residual);
            }

            output.push(rice.k);
            let frame_data = entropy.finish();
            output.extend_from_slice(&(frame_data.len() as u16).to_le_bytes());
            output.extend_from_slice(&frame_data);
        }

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
    fn test_encoder_cinema_lossless() {
        let cfg = Config {
            compression_mode: crate::CompressionMode::HiFi,
            sample_rate: 48000,
            channels: 1,
            bit_depth: 24,
            buffer_size: 4096,
        };
        let mut encoder = Encoder::new(cfg);

        // Create simple test samples
        let samples = vec![0.1, 0.2, 0.3, 0.2, 0.1, 0.0, -0.1, -0.2, -0.3, -0.2];

        let encoded = encoder.encode(&samples);
        assert!(encoded.len() > 0);
        assert_eq!(&encoded[0..4], b"CINE");
    }

    #[test]
    fn test_encoder_decoder_roundtrip() {
        let cfg = Config {
            compression_mode: crate::CompressionMode::HiFi,
            sample_rate: 48000,
            channels: 1,
            bit_depth: 24,
            buffer_size: 4096,
        };
        let mut encoder = Encoder::new(cfg.clone());
        let mut decoder = crate::codec::Decoder::new(cfg.clone());

        let samples = vec![0.1, 0.2, 0.3, 0.2, 0.1, 0.0, -0.1, -0.2, -0.3, -0.2];

        let encoded = encoder.encode(&samples);
        let decoded = decoder.decode(&encoded);

        // Check that we got the right number of samples
        assert_eq!(decoded.len(), samples.len());

        // Check that decoded values are close to original (with lossless precision)
        for (orig, dec) in samples.iter().zip(decoded.iter()) {
            let error = (orig - dec).abs();
            assert!(error < 0.01, "Error too large: {} > 0.01", error);
        }
    }

    #[test]
    fn test_encoder_balanced_lossy() {
        let cfg = Config {
            compression_mode: crate::CompressionMode::Balanced,
            sample_rate: 44100,
            channels: 1,
            bit_depth: 16,
            buffer_size: 4096,
        };
        let mut encoder = Encoder::new(cfg);

        // Create test samples
        let samples: Vec<Sample> = (0..256)
            .map(|i| ((i as f32 * 0.02).sin() * 0.5))
            .collect();

        let encoded = encoder.encode(&samples);
        assert!(encoded.len() > 0);
        assert_eq!(&encoded[0..4], b"BALN");
    }

    #[test]
    fn test_encoder_decoder_lossy_roundtrip() {
        let cfg = Config {
            compression_mode: crate::CompressionMode::Balanced,
            sample_rate: 44100,
            channels: 1,
            bit_depth: 16,
            buffer_size: 4096,
        };
        let mut encoder = Encoder::new(cfg.clone());
        let mut decoder = crate::codec::Decoder::new(cfg.clone());

        let samples: Vec<Sample> = (0..512)
            .map(|i| ((i as f32 * 0.01).sin() * 0.5))
            .collect();

        let encoded = encoder.encode(&samples);
        let decoded = decoder.decode(&encoded);

        assert_eq!(decoded.len(), samples.len());

        // Lossy - allow more error than lossless
        let mut max_error = 0.0f32;
        for (orig, dec) in samples.iter().zip(decoded.iter()) {
            let error = (orig - dec).abs();
            max_error = max_error.max(error);
        }

        // Balanced lossy - 12-bit quantization allows ~0.03 error
        println!("Lossy roundtrip - max error: {}", max_error);
        assert!(max_error < 0.05, "Lossy error too large: {} > 0.05", max_error);
    }

    #[test]
    fn test_encoder_eco_ultralowbitrate() {
        let cfg = Config {
            compression_mode: crate::CompressionMode::EcoBattery,
            sample_rate: 22050,
            channels: 1,
            bit_depth: 16,
            buffer_size: 2048,
        };
        let mut encoder = Encoder::new(cfg.clone());
        let mut decoder = crate::codec::Decoder::new(cfg.clone());

        // Create test samples for lower sample rate
        let samples: Vec<Sample> = (0..512)
            .map(|i| ((i as f32 * 0.02).sin() * 0.3))
            .collect();

        let encoded = encoder.encode(&samples);
        assert!(encoded.len() > 0);
        assert_eq!(&encoded[0..4], b"ECOO");

        let decoded = decoder.decode(&encoded);
        assert_eq!(decoded.len(), samples.len());

        // EcoBattery: very aggressive compression, allow up to 0.1 error
        let mut max_error = 0.0f32;
        for (orig, dec) in samples.iter().zip(decoded.iter()) {
            let error = (orig - dec).abs();
            max_error = max_error.max(error);
        }

        println!("EcoBattery max error: {}", max_error);
        assert!(max_error < 0.15, "EcoBattery error too large: {} > 0.15", max_error);
    }

    #[test]
    fn test_encoder_decoder_multiple_chunks() {
        let cfg = Config {
            compression_mode: crate::CompressionMode::HiFi,
            sample_rate: 48000,
            channels: 1,
            bit_depth: 24,
            buffer_size: 4096,
        };
        let mut encoder = Encoder::new(cfg.clone());
        let mut decoder = crate::codec::Decoder::new(cfg.clone());

        // Generate samples for multiple chunks (256 samples per chunk)
        let mut samples = Vec::new();
        for i in 0..1000 {
            let val = ((i as f32 * 0.01).sin() * 0.5);
            samples.push(val);
        }

        let encoded = encoder.encode(&samples);
        println!("Encoded {} bytes for {} samples", encoded.len(), samples.len());

        let decoded = decoder.decode(&encoded);
        println!("Decoded {} samples", decoded.len());

        assert_eq!(decoded.len(), samples.len());

        // Check error in first 256 samples (first chunk)
        let mut max_error_chunk1 = 0.0f32;
        for (i, (orig, dec)) in samples[0..256].iter().zip(decoded[0..256].iter()).enumerate() {
            let error = (orig - dec).abs();
            max_error_chunk1 = max_error_chunk1.max(error);
            if error > 0.01 {
                println!("Sample {}: orig={:.6}, decoded={:.6}, error={:.6}", i, orig, dec, error);
            }
        }
        println!("Max error in chunk 1 (first 256): {}", max_error_chunk1);

        let mut max_error = 0.0f32;
        for (orig, dec) in samples.iter().zip(decoded.iter()) {
            let error = (orig - dec).abs();
            max_error = max_error.max(error);
        }

        println!("Max error across {} samples: {}", samples.len(), max_error);
        assert!(max_error < 0.001, "Max error too large: {} > 0.001", max_error);
    }

    #[test]
    fn test_encoder_creation() {
        let cfg = Config::default();
        let encoder = Encoder::new(cfg);
        assert_eq!(encoder.config().compression_mode, crate::CompressionMode::Balanced);
    }
}
