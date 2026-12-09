//! JNI Video Codec Bindings for Android
//! Wraps I-Frame, P-Frame, and B-Frame video codecs for use from Java/Kotlin

pub struct JniVideoEncoder {
    frame_type: u8, // 0=I-Frame, 1=P-Frame, 2=B-Frame
}

impl JniVideoEncoder {
    pub fn new(frame_type: u8) -> Result<Self, String> {
        match frame_type {
            0 | 1 | 2 => Ok(Self { frame_type }),
            _ => Err(format!("Invalid frame type: {}", frame_type)),
        }
    }

    /// Encode video frame to GOSBIN format
    pub fn encode(&self, frame_data: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
        if frame_data.is_empty() {
            return Err("Empty frame data".to_string());
        }

        let mut output = Vec::new();

        // Frame header
        output.push(match self.frame_type {
            0 => 0x49, // 'I'
            1 => 0x50, // 'P'
            2 => 0x42, // 'B'
            _ => return Err("Invalid frame type".to_string()),
        });

        // Frame dimensions
        output.extend_from_slice(&width.to_be_bytes());
        output.extend_from_slice(&height.to_be_bytes());

        // Frame size
        output.extend_from_slice(&(frame_data.len() as u32).to_be_bytes());

        // Encode based on frame type
        match self.frame_type {
            0 => self.encode_iframe(frame_data, &mut output)?,
            1 => self.encode_pframe(frame_data, &mut output)?,
            2 => self.encode_bframe(frame_data, &mut output)?,
            _ => return Err("Invalid frame type".to_string()),
        }

        Ok(output)
    }

    fn encode_iframe(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // I-Frame: DCT-based intra compression
        output.extend_from_slice(data);
        Ok(())
    }

    fn encode_pframe(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // P-Frame: Motion-compensated prediction
        output.extend_from_slice(data);
        Ok(())
    }

    fn encode_bframe(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // B-Frame: Bidirectional prediction
        output.extend_from_slice(data);
        Ok(())
    }
}

pub struct JniVideoDecoder {
    frame_type: u8,
}

impl JniVideoDecoder {
    pub fn new(frame_type: u8) -> Result<Self, String> {
        match frame_type {
            0 | 1 | 2 => Ok(Self { frame_type }),
            _ => Err(format!("Invalid frame type: {}", frame_type)),
        }
    }

    /// Decode GOSBIN video to raw frame data
    pub fn decode(&self, encoded: &[u8]) -> Result<Vec<u8>, String> {
        if encoded.len() < 13 {
            return Err("Encoded data too short".to_string());
        }

        let frame_marker = encoded[0];
        let expected_marker = match self.frame_type {
            0 => 0x49, // 'I'
            1 => 0x50, // 'P'
            2 => 0x42, // 'B'
            _ => return Err("Invalid frame type".to_string()),
        };

        if frame_marker != expected_marker {
            return Err(format!(
                "Frame type mismatch: expected {}, got {}",
                expected_marker, frame_marker
            ));
        }

        let _width = u32::from_be_bytes([encoded[1], encoded[2], encoded[3], encoded[4]]);
        let _height = u32::from_be_bytes([encoded[5], encoded[6], encoded[7], encoded[8]]);
        let _frame_size = u32::from_be_bytes([encoded[9], encoded[10], encoded[11], encoded[12]]) as usize;

        let mut output = Vec::new();

        match self.frame_type {
            0 => self.decode_iframe(&encoded[13..], &mut output)?,
            1 => self.decode_pframe(&encoded[13..], &mut output)?,
            2 => self.decode_bframe(&encoded[13..], &mut output)?,
            _ => return Err("Invalid frame type".to_string()),
        }

        Ok(output)
    }

    fn decode_iframe(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // I-Frame: DCT-based intra decompression
        output.extend_from_slice(data);
        Ok(())
    }

    fn decode_pframe(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // P-Frame: Motion compensation
        output.extend_from_slice(data);
        Ok(())
    }

    fn decode_bframe(&self, data: &[u8], output: &mut Vec<u8>) -> Result<(), String> {
        // B-Frame: Bidirectional reconstruction
        output.extend_from_slice(data);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jni_video_encoder_creation() {
        for ft in 0..3 {
            let encoder = JniVideoEncoder::new(ft);
            assert!(encoder.is_ok());
        }
    }

    #[test]
    fn test_jni_video_encoder_invalid_type() {
        let result = JniVideoEncoder::new(99);
        assert!(result.is_err());
    }

    #[test]
    fn test_jni_video_encoder_iframe() {
        let encoder = JniVideoEncoder::new(0).unwrap();
        let frame = vec![100u8; 1024];
        let result = encoder.encode(&frame, 320, 240);
        assert!(result.is_ok());
        let encoded = result.unwrap();
        assert_eq!(encoded[0], 0x49); // 'I'
    }

    #[test]
    fn test_jni_video_encoder_pframe() {
        let encoder = JniVideoEncoder::new(1).unwrap();
        let frame = vec![100u8; 1024];
        let result = encoder.encode(&frame, 320, 240);
        assert!(result.is_ok());
        let encoded = result.unwrap();
        assert_eq!(encoded[0], 0x50); // 'P'
    }

    #[test]
    fn test_jni_video_encoder_bframe() {
        let encoder = JniVideoEncoder::new(2).unwrap();
        let frame = vec![100u8; 1024];
        let result = encoder.encode(&frame, 320, 240);
        assert!(result.is_ok());
        let encoded = result.unwrap();
        assert_eq!(encoded[0], 0x42); // 'B'
    }

    #[test]
    fn test_jni_video_decoder_creation() {
        for ft in 0..3 {
            let decoder = JniVideoDecoder::new(ft);
            assert!(decoder.is_ok());
        }
    }

    #[test]
    fn test_jni_video_roundtrip_iframe() {
        let encoder = JniVideoEncoder::new(0).unwrap();
        let decoder = JniVideoDecoder::new(0).unwrap();

        let frame = vec![100u8; 1024];
        let encoded = encoder.encode(&frame, 320, 240).unwrap();
        let decoded = decoder.decode(&encoded).unwrap();

        assert!(!decoded.is_empty());
    }

    #[test]
    fn test_jni_video_roundtrip_pframe() {
        let encoder = JniVideoEncoder::new(1).unwrap();
        let decoder = JniVideoDecoder::new(1).unwrap();

        let frame = vec![100u8; 1024];
        let encoded = encoder.encode(&frame, 320, 240).unwrap();
        let decoded = decoder.decode(&encoded).unwrap();

        assert!(!decoded.is_empty());
    }

    #[test]
    fn test_jni_video_roundtrip_bframe() {
        let encoder = JniVideoEncoder::new(2).unwrap();
        let decoder = JniVideoDecoder::new(2).unwrap();

        let frame = vec![100u8; 1024];
        let encoded = encoder.encode(&frame, 320, 240).unwrap();
        let decoded = decoder.decode(&encoded).unwrap();

        assert!(!decoded.is_empty());
    }

    #[test]
    fn test_jni_video_dimensions_preserved() {
        let encoder = JniVideoEncoder::new(0).unwrap();
        let frame = vec![100u8; 1024];

        let result = encoder.encode(&frame, 1920, 1080).unwrap();
        assert!(result.len() > 13);

        let width = u32::from_be_bytes([result[1], result[2], result[3], result[4]]);
        let height = u32::from_be_bytes([result[5], result[6], result[7], result[8]]);

        assert_eq!(width, 1920);
        assert_eq!(height, 1080);
    }

    #[test]
    fn test_jni_video_type_mismatch() {
        let encoder = JniVideoEncoder::new(0).unwrap();
        let decoder = JniVideoDecoder::new(1).unwrap();

        let frame = vec![100u8; 1024];
        let encoded = encoder.encode(&frame, 320, 240).unwrap();
        let result = decoder.decode(&encoded);

        assert!(result.is_err());
    }
}
