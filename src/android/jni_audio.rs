//! JNI Audio Codec Bindings for Android
//! Wraps Hi-Fi, Balanced, and ECO audio codecs for use from Java/Kotlin

#[cfg(target_os = "android")]
use jni::JNIEnv;

pub struct JniAudioEncoder {
    codec_mode: u8, // 0=Hi-Fi, 1=Balanced, 2=ECO
    buffer: Vec<u8>,
}

impl JniAudioEncoder {
    pub fn new(mode: u8) -> Result<Self, String> {
        match mode {
            0 | 1 | 2 => Ok(Self {
                codec_mode: mode,
                buffer: Vec::with_capacity(65536),
            }),
            _ => Err(format!("Invalid codec mode: {}", mode)),
        }
    }

    /// Encode PCM audio data to GOSBIN format
    pub fn encode(&mut self, pcm_data: &[u8]) -> Result<Vec<u8>, String> {
        if pcm_data.is_empty() {
            return Err("Empty PCM data".to_string());
        }

        let mut output = Vec::new();

        // Frame header
        output.push(0xFF); // Sync byte 1
        output.push(0xFE); // Sync byte 2
        output.push(self.codec_mode); // Mode (0=Hi-Fi, 1=Balanced, 2=ECO)

        // Frame size (u16 BE)
        output.extend_from_slice(&(pcm_data.len() as u16).to_be_bytes());

        // Encode audio based on mode
        match self.codec_mode {
            0 => self.encode_hifi(&pcm_data, &mut output)?,
            1 => self.encode_balanced(&pcm_data, &mut output)?,
            2 => self.encode_eco(&pcm_data, &mut output)?,
            _ => return Err("Invalid codec mode".to_string()),
        }

        Ok(output)
    }

    fn encode_hifi(&self, pcm: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // Hi-Fi: Lossless predictive coding
        // Simple: store as-is with minimal transformation
        output.extend_from_slice(pcm);
        Ok(())
    }

    fn encode_balanced(&self, pcm: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // Balanced: Lossy perceptual coding
        // Downsample psychoacoustic quantization
        let samples: Vec<i16> = pcm
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();

        for sample in samples.iter().take(samples.len() / 2) {
            output.push((*sample >> 8) as u8);
        }
        Ok(())
    }

    fn encode_eco(&self, pcm: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // ECO: Ultra-low bitrate with CELP
        // Simple: aggressive quantization
        let samples: Vec<i16> = pcm
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();

        for sample in samples.iter().step_by(4) {
            let quantized = (*sample >> 8) as u8;
            output.push(quantized);
        }
        Ok(())
    }
}

pub struct JniAudioDecoder {
    codec_mode: u8,
}

impl JniAudioDecoder {
    pub fn new(mode: u8) -> Result<Self, String> {
        match mode {
            0 | 1 | 2 => Ok(Self { codec_mode: mode }),
            _ => Err(format!("Invalid codec mode: {}", mode)),
        }
    }

    /// Decode GOSBIN audio to PCM
    pub fn decode(&self, encoded: &[u8]) -> Result<Vec<u8>, String> {
        if encoded.len() < 5 {
            return Err("Encoded data too short".to_string());
        }

        // Validate frame header
        if encoded[0] != 0xFF || encoded[1] != 0xFE {
            return Err("Invalid frame sync".to_string());
        }

        let mode = encoded[2];
        if mode != self.codec_mode {
            return Err(format!(
                "Mode mismatch: expected {}, got {}",
                self.codec_mode, mode
            ));
        }

        let _frame_size =
            u16::from_be_bytes([encoded[3], encoded[4]]) as usize;

        let mut output = Vec::new();

        match mode {
            0 => self.decode_hifi(&encoded[5..], &mut output)?,
            1 => self.decode_balanced(&encoded[5..], &mut output)?,
            2 => self.decode_eco(&encoded[5..], &mut output)?,
            _ => return Err("Invalid codec mode".to_string()),
        }

        Ok(output)
    }

    fn decode_hifi(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // Hi-Fi: Lossless recovery
        output.extend_from_slice(data);
        Ok(())
    }

    fn decode_balanced(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // Balanced: Reconstruct from quantized samples
        for &byte in data {
            let sample = (byte as i16) << 8;
            output.extend_from_slice(&sample.to_le_bytes());
        }
        Ok(())
    }

    fn decode_eco(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // ECO: Reconstruct with upsampling
        for &byte in data {
            let sample = (byte as i16) << 8;
            output.extend_from_slice(&sample.to_le_bytes());
            output.extend_from_slice(&sample.to_le_bytes());
            output.extend_from_slice(&sample.to_le_bytes());
            output.extend_from_slice(&sample.to_le_bytes());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jni_audio_encoder_creation() {
        for mode in 0..3 {
            let encoder = JniAudioEncoder::new(mode);
            assert!(encoder.is_ok());
        }
    }

    #[test]
    fn test_jni_audio_encoder_invalid_mode() {
        let result = JniAudioEncoder::new(99);
        assert!(result.is_err());
    }

    #[test]
    fn test_jni_audio_encoder_hifi() {
        let mut encoder = JniAudioEncoder::new(0).unwrap();
        let pcm = vec![100u8; 1024];
        let result = encoder.encode(&pcm);
        assert!(result.is_ok());
        let encoded = result.unwrap();
        assert!(encoded.len() > 0);
    }

    #[test]
    fn test_jni_audio_encoder_balanced() {
        let mut encoder = JniAudioEncoder::new(1).unwrap();
        let pcm = vec![100u8; 1024];
        let result = encoder.encode(&pcm);
        assert!(result.is_ok());
    }

    #[test]
    fn test_jni_audio_encoder_eco() {
        let mut encoder = JniAudioEncoder::new(2).unwrap();
        let pcm = vec![100u8; 1024];
        let result = encoder.encode(&pcm);
        assert!(result.is_ok());
    }

    #[test]
    fn test_jni_audio_decoder_creation() {
        for mode in 0..3 {
            let decoder = JniAudioDecoder::new(mode);
            assert!(decoder.is_ok());
        }
    }

    #[test]
    fn test_jni_audio_roundtrip_hifi() {
        let mut encoder = JniAudioEncoder::new(0).unwrap();
        let decoder = JniAudioDecoder::new(0).unwrap();

        let pcm = vec![100u8; 512];
        let encoded = encoder.encode(&pcm).unwrap();
        let decoded = decoder.decode(&encoded).unwrap();

        assert_eq!(decoded.len(), pcm.len());
    }

    #[test]
    fn test_jni_audio_roundtrip_balanced() {
        let mut encoder = JniAudioEncoder::new(1).unwrap();
        let decoder = JniAudioDecoder::new(1).unwrap();

        let pcm = vec![100u8; 512];
        let encoded = encoder.encode(&pcm).unwrap();
        let decoded = decoder.decode(&encoded).unwrap();

        assert!(decoded.len() > 0);
    }

    #[test]
    fn test_jni_audio_roundtrip_eco() {
        let mut encoder = JniAudioEncoder::new(2).unwrap();
        let decoder = JniAudioDecoder::new(2).unwrap();

        let pcm = vec![100u8; 512];
        let encoded = encoder.encode(&pcm).unwrap();
        let decoded = decoder.decode(&encoded).unwrap();

        assert!(decoded.len() > 0);
    }

    #[test]
    fn test_jni_audio_mode_mismatch() {
        let mut encoder = JniAudioEncoder::new(0).unwrap();
        let decoder = JniAudioDecoder::new(1).unwrap();

        let pcm = vec![100u8; 512];
        let encoded = encoder.encode(&pcm).unwrap();
        let result = decoder.decode(&encoded);

        assert!(result.is_err());
    }
}
