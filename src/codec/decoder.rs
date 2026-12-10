//! MMPT2 Decoder - converts MMPT2 bitstream to PCM audio

use crate::{Config, Sample};
use super::predictor::{LinearPredictor, PredictionMethod};
use super::entropy::{EntropyDecoder, RiceParam};

/// Decoder for MPT4.5 codec
pub struct Decoder {
    config: Config,
    predictor: LinearPredictor,
}

impl Decoder {
    /// Create new decoder with configuration
    pub fn new(config: Config) -> Self {
        Self {
            config,
            predictor: LinearPredictor::new(2),
        }
    }

    /// Decode MPT4.5 bitstream to PCM samples
    pub fn decode(&mut self, bitstream: &[u8]) -> Vec<Sample> {
        if bitstream.len() < 4 {
            return Vec::new();
        }

        // Identify format marker
        match &bitstream[0..4] {
            b"GSBI" => crate::gosbi::decode(bitstream)
                .map(|pcm| pcm.samples.iter().map(|&v| v as f32 / 32768.0).collect())
                .unwrap_or_default(),
            b"CINE" => self.decode_cinema_lossless(bitstream),
            b"BALN" => self.decode_balanced(bitstream),
            b"ECOO" => self.decode_eco(bitstream),
            _ => Vec::new(),
        }
    }

    /// Decode Cinema (lossless)
    fn decode_cinema_lossless(&mut self, bitstream: &[u8]) -> Vec<Sample> {
        if bitstream.len() < 8 {
            return Vec::new();
        }

        let sample_count =
            u32::from_le_bytes([bitstream[4], bitstream[5], bitstream[6], bitstream[7]]) as usize;

        let mut output = Vec::with_capacity(sample_count);
        let mut pos = 8;

        // Decode subframes
        while pos < bitstream.len() && output.len() < sample_count {
            if pos + 2 >= bitstream.len() {
                break;
            }

            // Read prediction method
            let method_byte = bitstream[pos];
            pos += 1;

            let method = match method_byte {
                0 => PredictionMethod::None,
                1 => PredictionMethod::Previous,
                2 => PredictionMethod::Linear,
                3 => PredictionMethod::Quadratic,
                _ => break,
            };

            self.predictor.set_method(method);
            self.predictor.reset();

            // Read number of samples in this subframe
            if pos + 2 > bitstream.len() {
                break;
            }
            let subframe_samples =
                u16::from_le_bytes([bitstream[pos], bitstream[pos + 1]]) as usize;
            pos += 2;

            // Read Rice parameter
            if pos >= bitstream.len() {
                break;
            }
            let k = bitstream[pos];
            pos += 1;

            // Read subframe data size
            if pos + 2 > bitstream.len() {
                break;
            }
            let frame_size =
                u16::from_le_bytes([bitstream[pos], bitstream[pos + 1]]) as usize;
            pos += 2;

            if pos + frame_size > bitstream.len() {
                break;
            }

            let frame_data = &bitstream[pos..pos + frame_size];
            pos += frame_size;

            let rice = RiceParam::new(k);
            let mut entropy_decoder = EntropyDecoder::new(frame_data, rice);

            // Decode residuals and reconstruct samples (exactly subframe_samples)
            for _ in 0..subframe_samples {
                if output.len() >= sample_count {
                    break;
                }

                if let Some(encoded_residual) = entropy_decoder.decode() {
                    let residual = LinearPredictor::decode_residual(encoded_residual);
                    let predicted = self.predictor.predict();
                    let sample = predicted + residual;

                    self.predictor.update(sample);
                    output.push(sample);
                } else {
                    break;
                }
            }
        }

        // Convert i32 back to f32
        output
            .into_iter()
            .take(sample_count)
            .map(|s| s as f32 / 32768.0)
            .collect()
    }

    fn decode_balanced(&mut self, bitstream: &[u8]) -> Vec<Sample> {
        if bitstream.len() < 8 {
            return Vec::new();
        }

        let sample_count =
            u32::from_le_bytes([bitstream[4], bitstream[5], bitstream[6], bitstream[7]]) as usize;

        let mut output = Vec::with_capacity(sample_count);
        let mut pos = 8;

        // Create quantizer for lossy decoding
        let _quantizer = crate::codec::lossy::PsychoacousticQuantizer::new(12, 0.5);

        // Decode subframes
        while pos < bitstream.len() && output.len() < sample_count {
            if pos + 2 >= bitstream.len() {
                break;
            }

            // Read prediction method
            let method_byte = bitstream[pos];
            pos += 1;

            let method = match method_byte {
                0 => PredictionMethod::None,
                1 => PredictionMethod::Previous,
                2 => PredictionMethod::Linear,
                3 => PredictionMethod::Quadratic,
                _ => break,
            };

            self.predictor.set_method(method);
            self.predictor.reset();

            // Read number of samples
            if pos + 2 > bitstream.len() {
                break;
            }
            let subframe_samples =
                u16::from_le_bytes([bitstream[pos], bitstream[pos + 1]]) as usize;
            pos += 2;

            // Read Rice parameter
            if pos >= bitstream.len() {
                break;
            }
            let k = bitstream[pos];
            pos += 1;

            // Read subframe data size
            if pos + 2 > bitstream.len() {
                break;
            }
            let frame_size =
                u16::from_le_bytes([bitstream[pos], bitstream[pos + 1]]) as usize;
            pos += 2;

            if pos + frame_size > bitstream.len() {
                break;
            }

            let frame_data = &bitstream[pos..pos + frame_size];
            pos += frame_size;

            let rice = RiceParam::new(k);
            let mut entropy_decoder = EntropyDecoder::new(frame_data, rice);

            // Decode residuals and reconstruct samples
            for _ in 0..subframe_samples {
                if output.len() >= sample_count {
                    break;
                }

                if let Some(encoded_residual) = entropy_decoder.decode() {
                    let residual = LinearPredictor::decode_residual(encoded_residual);
                    let predicted = self.predictor.predict();
                    let sample = predicted + residual;

                    self.predictor.update(sample);
                    output.push(sample);
                } else {
                    break;
                }
            }
        }

        // Convert i32 back to f32
        output
            .into_iter()
            .take(sample_count)
            .map(|s| s as f32 / 2048.0)
            .collect()
    }

    fn decode_eco(&mut self, bitstream: &[u8]) -> Vec<Sample> {
        if bitstream.len() < 9 {
            return Vec::new();
        }

        let sample_count =
            u32::from_le_bytes([bitstream[4], bitstream[5], bitstream[6], bitstream[7]]) as usize;

        let downsample_factor = bitstream[8];
        let mut pos = 9;
        let mut output = Vec::new();

        // Decode subframes
        while pos < bitstream.len() && output.len() < sample_count {
            if pos + 2 >= bitstream.len() {
                break;
            }

            // Read prediction method
            let method_byte = bitstream[pos];
            pos += 1;

            let method = match method_byte {
                0 => PredictionMethod::None,
                1 => PredictionMethod::Previous,
                2 => PredictionMethod::Linear,
                3 => PredictionMethod::Quadratic,
                _ => break,
            };

            self.predictor.set_method(method);
            self.predictor.reset();

            // Read number of samples
            if pos + 2 > bitstream.len() {
                break;
            }
            let subframe_samples =
                u16::from_le_bytes([bitstream[pos], bitstream[pos + 1]]) as usize;
            pos += 2;

            // Read Rice parameter
            if pos >= bitstream.len() {
                break;
            }
            let k = bitstream[pos];
            pos += 1;

            // Read subframe data size
            if pos + 2 > bitstream.len() {
                break;
            }
            let frame_size =
                u16::from_le_bytes([bitstream[pos], bitstream[pos + 1]]) as usize;
            pos += 2;

            if pos + frame_size > bitstream.len() {
                break;
            }

            let frame_data = &bitstream[pos..pos + frame_size];
            pos += frame_size;

            let rice = RiceParam::new(k);
            let mut entropy_decoder = EntropyDecoder::new(frame_data, rice);

            // Decode residuals
            for _ in 0..subframe_samples {
                if let Some(encoded_residual) = entropy_decoder.decode() {
                    let residual = LinearPredictor::decode_residual(encoded_residual);
                    let predicted = self.predictor.predict();
                    let sample = predicted + residual;

                    self.predictor.update(sample);
                    output.push(sample);
                } else {
                    break;
                }
            }
        }

        // Upsample back to original sample rate
        let upsampled = crate::codec::eco::EcoBatteryQuantizer::upsample(&output, downsample_factor);

        // Convert i32 back to f32
        upsampled
            .into_iter()
            .take(sample_count)
            .map(|s| s as f32 / 32768.0)
            .collect()
    }

    /// Get current configuration
    pub fn config(&self) -> &Config {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::Encoder;

    #[test]
    fn test_decoder_roundtrip() {
        let cfg = Config {
            compression_mode: crate::CompressionMode::HiFi,
            sample_rate: 48000,
            channels: 1,
            bit_depth: 24,
            buffer_size: 4096,
        };

        let mut encoder = Encoder::new(cfg.clone());
        let original: Vec<Sample> = (0..256)
            .map(|i| ((i as f32 * 0.01).sin() * 0.5))
            .collect();

        let encoded = encoder.encode(&original);

        let mut decoder = Decoder::new(cfg);
        let decoded = decoder.decode(&encoded);

        assert_eq!(decoded.len(), original.len());
        // Lossless - should match within floating point precision
        for (orig, dec) in original.iter().zip(decoded.iter()) {
            assert!((orig - dec).abs() < 0.001);
        }
    }

    #[test]
    fn test_decoder_creation() {
        let cfg = Config::default();
        let decoder = Decoder::new(cfg);
        assert_eq!(decoder.config().channels, 2);
    }
}
