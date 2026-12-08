//! Android JNI bindings for Motor de Audio codec

#[cfg(target_os = "android")]
pub mod jni_bindings;

#[cfg(target_os = "android")]
pub use jni_bindings::*;

/// Android codec wrapper for JNI
pub struct AndroidAudioCodec {
    encoder_cinema: crate::Encoder,
    encoder_balanced: crate::Encoder,
    encoder_eco: crate::Encoder,
    decoder_cinema: crate::Decoder,
    decoder_balanced: crate::Decoder,
    decoder_eco: crate::Decoder,
}

impl AndroidAudioCodec {
    /// Create new Android codec wrapper
    pub fn new() -> Self {
        Self {
            encoder_cinema: crate::Encoder::new(crate::Config {
                quality: crate::Quality::Cinema,
                sample_rate: 48000,
                channels: 2,
                buffer_size: 4096,
            }),
            encoder_balanced: crate::Encoder::new(crate::Config {
                quality: crate::Quality::Balanced,
                sample_rate: 44100,
                channels: 2,
                buffer_size: 4096,
            }),
            encoder_eco: crate::Encoder::new(crate::Config {
                quality: crate::Quality::EcoBattery,
                sample_rate: 22050,
                channels: 1,
                buffer_size: 2048,
            }),
            decoder_cinema: crate::Decoder::new(crate::Config {
                quality: crate::Quality::Cinema,
                sample_rate: 48000,
                channels: 2,
                buffer_size: 4096,
            }),
            decoder_balanced: crate::Decoder::new(crate::Config {
                quality: crate::Quality::Balanced,
                sample_rate: 44100,
                channels: 2,
                buffer_size: 4096,
            }),
            decoder_eco: crate::Decoder::new(crate::Config {
                quality: crate::Quality::EcoBattery,
                sample_rate: 22050,
                channels: 1,
                buffer_size: 2048,
            }),
        }
    }

    /// Encode audio based on quality
    pub fn encode(&mut self, samples: &[f32], quality: u8) -> Vec<u8> {
        match quality {
            0 => self.encoder_cinema.encode(samples),
            1 => self.encoder_balanced.encode(samples),
            2 => self.encoder_eco.encode(samples),
            _ => Vec::new(),
        }
    }

    /// Decode audio
    pub fn decode(&mut self, data: &[u8]) -> Vec<f32> {
        // Auto-detect quality from header
        if data.len() < 4 {
            return Vec::new();
        }

        match &data[0..4] {
            b"CINE" => self.decoder_cinema.decode(data),
            b"BALN" => self.decoder_balanced.decode(data),
            b"ECOO" => self.decoder_eco.decode(data),
            _ => Vec::new(),
        }
    }
}

impl Default for AndroidAudioCodec {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_android_codec_creation() {
        let _codec = AndroidAudioCodec::new();
    }
}
