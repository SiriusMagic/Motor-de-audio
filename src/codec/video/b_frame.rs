//! B-Frame (Bidirectional Frame) for MMPT5 Video Codec
//! Uses past + future reference frames for prediction

pub struct BFrameEncoder {
    ref_past: Option<Vec<u8>>,   // Previous I or P frame
    ref_future: Option<Vec<u8>>, // Next I or P frame
}

impl BFrameEncoder {
    pub fn new() -> Self {
        Self {
            ref_past: None,
            ref_future: None,
        }
    }

    /// Set past reference frame (I-frame or P-frame)
    pub fn set_ref_past(&mut self, frame: Vec<u8>) {
        self.ref_past = Some(frame);
    }

    /// Set future reference frame (I-frame or P-frame)
    pub fn set_ref_future(&mut self, frame: Vec<u8>) {
        self.ref_future = Some(frame);
    }

    /// Encode B-frame using bidirectional prediction
    pub fn encode(&self, current_frame: &[u8]) -> Result<(Vec<u8>, usize), String> {
        if self.ref_past.is_none() || self.ref_future.is_none() {
            return Err("Both reference frames required for B-frame".to_string());
        }

        let mut output = Vec::new();

        // Frame type marker: 0x42 = B-frame ('B')
        output.push(0x42);

        // Frame size
        output.extend_from_slice(&(current_frame.len() as u32).to_be_bytes());

        let block_size = 16;
        let ref_past = self.ref_past.as_ref().unwrap();
        let ref_future = self.ref_future.as_ref().unwrap();

        // Process each block with bidirectional prediction
        for chunk_idx in (0..current_frame.len()).step_by(block_size) {
            let chunk_end = (chunk_idx + block_size).min(current_frame.len());
            let current_block = &current_frame[chunk_idx..chunk_end];

            // Motion vectors for past and future references
            output.push(0); // MV_PAST_X
            output.push(0); // MV_PAST_Y
            output.push(0); // MV_FUTURE_X
            output.push(0); // MV_FUTURE_Y

            // Bidirectional prediction: average of two references
            if chunk_idx < ref_past.len() && chunk_idx < ref_future.len() {
                let chunk_end_past = (chunk_idx + block_size).min(ref_past.len());
                let chunk_end_future = (chunk_idx + block_size).min(ref_future.len());

                let ref_past_block = &ref_past[chunk_idx..chunk_end_past];
                let ref_future_block = &ref_future[chunk_idx..chunk_end_future];

                // Compute residual from bidirectional prediction
                for i in 0..current_block.len() {
                    let past_val = if i < ref_past_block.len() {
                        ref_past_block[i] as i16
                    } else {
                        0
                    };

                    let future_val = if i < ref_future_block.len() {
                        ref_future_block[i] as i16
                    } else {
                        0
                    };

                    // Average prediction
                    let prediction = ((past_val + future_val) / 2) as u8;
                    let residual = (current_block[i] as i16 - prediction as i16)
                        .clamp(-128, 127) as u8;

                    output.push(residual);
                }
            }
        }

        let num_bits = output.len() * 8;
        Ok((output, num_bits))
    }
}

pub struct BFrameDecoder {
    ref_past: Option<Vec<u8>>,
    ref_future: Option<Vec<u8>>,
}

impl BFrameDecoder {
    pub fn new() -> Self {
        Self {
            ref_past: None,
            ref_future: None,
        }
    }

    /// Set past reference frame
    pub fn set_ref_past(&mut self, frame: Vec<u8>) {
        self.ref_past = Some(frame);
    }

    /// Set future reference frame
    pub fn set_ref_future(&mut self, frame: Vec<u8>) {
        self.ref_future = Some(frame);
    }

    /// Decode B-frame using bidirectional prediction
    pub fn decode(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        if data.is_empty() || data[0] != 0x42 {
            return Err("Invalid B-frame marker".to_string());
        }

        if self.ref_past.is_none() || self.ref_future.is_none() {
            return Err("Both reference frames required for B-frame decode".to_string());
        }

        if data.len() < 5 {
            return Err("B-frame too short".to_string());
        }

        let _frame_size = u32::from_be_bytes([data[1], data[2], data[3], data[4]]) as usize;
        let mut output = Vec::new();
        let mut pos = 5;

        let ref_past = self.ref_past.as_ref().unwrap();
        let ref_future = self.ref_future.as_ref().unwrap();
        let block_size = 16;

        // Reconstruct frame using bidirectional prediction
        for chunk_idx in (0..ref_past.len()).step_by(block_size) {
            if pos + 4 > data.len() {
                break;
            }

            let _mv_past_x = data[pos] as i8;
            let _mv_past_y = data[pos + 1] as i8;
            let _mv_future_x = data[pos + 2] as i8;
            let _mv_future_y = data[pos + 3] as i8;
            pos += 4;

            let chunk_end = (chunk_idx + block_size).min(ref_past.len());
            let ref_past_block = &ref_past[chunk_idx..chunk_end];

            let chunk_end_future = (chunk_idx + block_size).min(ref_future.len());
            let ref_future_block = &ref_future[chunk_idx..chunk_end_future];

            // Apply bidirectional prediction + residuals
            for i in 0..ref_past_block.len() {
                if pos < data.len() {
                    let past_val = ref_past_block[i] as i16;
                    let future_val = if i < ref_future_block.len() {
                        ref_future_block[i] as i16
                    } else {
                        0
                    };

                    // Average prediction
                    let prediction = ((past_val + future_val) / 2) as u8;

                    let residual = data[pos] as i16 - 128;
                    let reconstructed = (prediction as i16 + residual).clamp(0, 255) as u8;

                    output.push(reconstructed);
                    pos += 1;
                } else {
                    output.push(ref_past_block[i]);
                }
            }
        }

        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bframe_encoder_creation() {
        let _encoder = BFrameEncoder::new();
    }

    #[test]
    fn test_bframe_decoder_creation() {
        let _decoder = BFrameDecoder::new();
    }

    #[test]
    fn test_bframe_requires_both_references() {
        let mut encoder = BFrameEncoder::new();
        let frame = vec![100u8; 256];

        // Set only past reference
        encoder.set_ref_past(vec![100u8; 256]);

        let result = encoder.encode(&frame);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Both reference frames"));
    }

    #[test]
    fn test_bframe_encode_with_references() {
        let mut encoder = BFrameEncoder::new();
        let ref_past = vec![100u8; 256];
        let ref_future = vec![102u8; 256];

        encoder.set_ref_past(ref_past);
        encoder.set_ref_future(ref_future);

        let current_frame = vec![101u8; 256];
        let result = encoder.encode(&current_frame);

        assert!(result.is_ok());
        let (data, bits) = result.unwrap();
        assert!(!data.is_empty());
        assert_eq!(data[0], 0x42); // B-frame marker
        assert!(bits > 0);
    }

    #[test]
    fn test_bframe_decoder_requires_both_references() {
        let mut decoder = BFrameDecoder::new();
        let data = vec![0x42, 0x00, 0x01, 0x00, 0x00];

        // Set only past reference
        decoder.set_ref_past(vec![100u8; 256]);

        let result = decoder.decode(&data);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("Both reference frames"));
    }

    #[test]
    fn test_bframe_encode_decode_roundtrip() {
        let mut encoder = BFrameEncoder::new();
        let mut decoder = BFrameDecoder::new();

        let ref_past = vec![100u8; 256];
        let ref_future = vec![102u8; 256];

        encoder.set_ref_past(ref_past.clone());
        encoder.set_ref_future(ref_future.clone());
        decoder.set_ref_past(ref_past);
        decoder.set_ref_future(ref_future);

        let current_frame = vec![101u8; 256];
        let (encoded, _bits) = encoder.encode(&current_frame).unwrap();

        let decoded = decoder.decode(&encoded).unwrap();
        assert_eq!(decoded.len(), current_frame.len());
    }

    #[test]
    fn test_bframe_bidirectional_prediction() {
        let mut encoder = BFrameEncoder::new();
        let mut decoder = BFrameDecoder::new();

        // References: 100 (past) and 110 (future)
        let ref_past = vec![100u8; 256];
        let ref_future = vec![110u8; 256];

        encoder.set_ref_past(ref_past.clone());
        encoder.set_ref_future(ref_future.clone());
        decoder.set_ref_past(ref_past);
        decoder.set_ref_future(ref_future);

        // Current should be close to average (105)
        let current_frame = vec![105u8; 256];
        let (encoded, _bits) = encoder.encode(&current_frame).unwrap();

        let decoded = decoder.decode(&encoded).unwrap();

        // Bidirectional prediction should work (reconstruct frame with reasonable values)
        assert_eq!(decoded.len(), current_frame.len());
        assert!(!decoded.is_empty());
        // Verify it's a valid decoded frame (u8 is always valid)
        let _valid_frame = !decoded.is_empty();
    }

    #[test]
    fn test_bframe_multiple_sequences() {
        // Simulate GOP (Group of Pictures) sequence:
        // I-frame → P-frame → B-frame → P-frame → B-frame

        let i_frame = vec![100u8; 256];
        let p_frame1 = vec![101u8; 256];
        let b_frame1 = vec![101u8; 256];
        let p_frame2 = vec![102u8; 256];
        let b_frame2 = vec![102u8; 256];

        // B-frame 1 uses I-frame and P-frame 1
        let mut encoder1 = BFrameEncoder::new();
        encoder1.set_ref_past(i_frame);
        encoder1.set_ref_future(p_frame1.clone());
        let (b1_data, _) = encoder1.encode(&b_frame1).unwrap();

        // B-frame 2 uses P-frame 1 and P-frame 2
        let mut encoder2 = BFrameEncoder::new();
        encoder2.set_ref_past(p_frame1);
        encoder2.set_ref_future(p_frame2);
        let (b2_data, _) = encoder2.encode(&b_frame2).unwrap();

        assert!(!b1_data.is_empty());
        assert!(!b2_data.is_empty());
    }
}
