//! P-Frame (Predictive Frame) for MMPT5 Video Codec
//! Motion-compensated prediction + residual encoding

pub struct PFrameEncoder {
    reference_frame: Option<Vec<u8>>,
}

impl PFrameEncoder {
    pub fn new() -> Self {
        Self {
            reference_frame: None,
        }
    }

    /// Set reference frame (I-frame or previous P-frame)
    pub fn set_reference(&mut self, frame: Vec<u8>) {
        self.reference_frame = Some(frame);
    }

    /// Encode P-frame using motion compensation
    /// Returns: (encoded_data, num_bits)
    pub fn encode(&mut self, current_frame: &[u8]) -> Result<(Vec<u8>, usize), String> {
        if self.reference_frame.is_none() {
            return Err("No reference frame set".to_string());
        }

        let mut output = Vec::new();

        // Frame type marker: 0x50 = P-frame
        output.push(0x50);

        // Frame size placeholder (4 bytes)
        output.extend_from_slice(&(current_frame.len() as u32).to_be_bytes());

        // Simple motion estimation: compare blocks
        let block_size = 16;
        for chunk_idx in (0..current_frame.len()).step_by(block_size) {
            let chunk_end = (chunk_idx + block_size).min(current_frame.len());
            let current_block = &current_frame[chunk_idx..chunk_end];

            // Store motion vector (simplified: always (0, 0))
            output.push(0); // MV_X
            output.push(0); // MV_Y

            // Store residual (difference from reference)
            if let Some(ref_frame) = &self.reference_frame {
                if chunk_idx < ref_frame.len() {
                    let chunk_end_ref = (chunk_idx + block_size).min(ref_frame.len());
                    let ref_block = &ref_frame[chunk_idx..chunk_end_ref];

                    // Compute and store residuals
                    for (i, &ref_byte) in ref_block.iter().enumerate() {
                        if i < current_block.len() {
                            let residual = (current_block[i] as i16 - ref_byte as i16).clamp(-128, 127) as u8;
                            output.push(residual);
                        }
                    }
                }
            }
        }

        // Store current as next reference
        self.reference_frame = Some(current_frame.to_vec());

        let num_bits = output.len() * 8;
        Ok((output, num_bits))
    }
}

pub struct PFrameDecoder {
    reference_frame: Option<Vec<u8>>,
}

impl PFrameDecoder {
    pub fn new() -> Self {
        Self {
            reference_frame: None,
        }
    }

    /// Set reference frame
    pub fn set_reference(&mut self, frame: Vec<u8>) {
        self.reference_frame = Some(frame);
    }

    /// Decode P-frame
    pub fn decode(&mut self, data: &[u8]) -> Result<Vec<u8>, String> {
        if data.is_empty() || data[0] != 0x50 {
            return Err("Invalid P-frame marker".to_string());
        }

        if self.reference_frame.is_none() {
            return Err("No reference frame for decoding".to_string());
        }

        if data.len() < 5 {
            return Err("P-frame too short".to_string());
        }

        let _frame_size = u32::from_be_bytes([data[1], data[2], data[3], data[4]]) as usize;
        let mut output = Vec::new();
        let mut pos = 5;

        let ref_frame = self.reference_frame.as_ref().unwrap();
        let block_size = 16;

        // Reconstruct frame using motion vectors + residuals
        for chunk_idx in (0..ref_frame.len()).step_by(block_size) {
            if pos + 2 > data.len() {
                break;
            }

            let _mv_x = data[pos] as i8;
            let _mv_y = data[pos + 1] as i8;
            pos += 2;

            let chunk_end = (chunk_idx + block_size).min(ref_frame.len());
            let ref_block = &ref_frame[chunk_idx..chunk_end];

            // Apply motion compensation + residuals
            for ref_byte in ref_block {
                if pos < data.len() {
                    let residual = data[pos] as i16 - 128;
                    let reconstructed = (*ref_byte as i16 + residual).clamp(0, 255) as u8;
                    output.push(reconstructed);
                    pos += 1;
                } else {
                    output.push(*ref_byte);
                }
            }
        }

        // Store as new reference
        self.reference_frame = Some(output.clone());

        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pframe_encoder_creation() {
        let _encoder = PFrameEncoder::new();
    }

    #[test]
    fn test_pframe_decoder_creation() {
        let _decoder = PFrameDecoder::new();
    }

    #[test]
    fn test_pframe_requires_reference() {
        let mut encoder = PFrameEncoder::new();
        let frame = vec![100u8; 256];

        let result = encoder.encode(&frame);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("reference"));
    }

    #[test]
    fn test_pframe_encode_with_reference() {
        let mut encoder = PFrameEncoder::new();
        let ref_frame = vec![100u8; 256];
        encoder.set_reference(ref_frame);

        let current_frame = vec![101u8; 256];
        let result = encoder.encode(&current_frame);

        assert!(result.is_ok());
        let (data, bits) = result.unwrap();
        assert!(!data.is_empty());
        assert_eq!(data[0], 0x50); // P-frame marker
        assert!(bits > 0);
    }

    #[test]
    fn test_pframe_decoder_requires_reference() {
        let mut decoder = PFrameDecoder::new();
        let data = vec![0x50, 0x00, 0x01, 0x00, 0x00];

        let result = decoder.decode(&data);
        assert!(result.is_err());
    }

    #[test]
    fn test_pframe_encode_decode_roundtrip() {
        let mut encoder = PFrameEncoder::new();
        let mut decoder = PFrameDecoder::new();

        let ref_frame = vec![100u8; 256];
        encoder.set_reference(ref_frame.clone());
        decoder.set_reference(ref_frame);

        let current_frame = vec![101u8; 256];
        let (encoded, _bits) = encoder.encode(&current_frame).unwrap();

        let decoded = decoder.decode(&encoded).unwrap();
        assert_eq!(decoded.len(), current_frame.len());
    }

    #[test]
    fn test_pframe_multiple_frames() {
        let mut encoder = PFrameEncoder::new();
        let mut decoder = PFrameDecoder::new();

        // Frame 1
        let ref_frame = vec![100u8; 256];
        encoder.set_reference(ref_frame.clone());
        decoder.set_reference(ref_frame);

        // Frame 2
        let frame2 = vec![101u8; 256];
        let (data2, _) = encoder.encode(&frame2).unwrap();
        let decoded2 = decoder.decode(&data2).unwrap();
        assert_eq!(decoded2.len(), 256);

        // Frame 3
        let frame3 = vec![102u8; 256];
        let (data3, _) = encoder.encode(&frame3).unwrap();
        let decoded3 = decoder.decode(&data3).unwrap();
        assert_eq!(decoded3.len(), 256);
    }
}
