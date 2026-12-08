/// Hi-Fi Lossless Codec (predictive coding)
pub type Sample = i16;

pub struct HiFiEncoder {
    pub sample_rate: u32,
    pub channels: u8,
    pub bit_depth: u8,
}

impl HiFiEncoder {
    pub fn new(sample_rate: u32, channels: u8, bit_depth: u8) -> Self {
        Self {
            sample_rate,
            channels,
            bit_depth,
        }
    }

    pub fn encode(&self, samples: &[Sample]) -> Result<Vec<u8>, String> {
        if samples.is_empty() {
            return Ok(vec![]);
        }

        let mut output = Vec::with_capacity(samples.len() * 2);
        output.push(0xFF);
        output.push(0xFE);

        let frame_size = 4096;
        for chunk in samples.chunks(frame_size) {
            self.encode_frame(chunk, &mut output)?;
        }

        output.push(0xFF);
        output.push(0xFF);

        Ok(output)
    }

    fn encode_frame(&self, samples: &[Sample], output: &mut Vec<u8>) -> Result<(), String> {
        let frame_size = samples.len() as u16;
        output.extend_from_slice(&frame_size.to_le_bytes());

        for (i, &sample) in samples.iter().enumerate() {
            let prediction = if i > 0 { samples[i-1] } else { 0 };
            let residue = sample.wrapping_sub(prediction);
            self.encode_residue(residue, output);
        }

        Ok(())
    }

    fn encode_residue(&self, residue: i16, output: &mut Vec<u8>) {
        let unsigned = if residue >= 0 {
            (residue as u16) << 1
        } else {
            ((-residue as u16) << 1) | 1
        };

        if unsigned <= 127 {
            output.push(unsigned as u8);
        } else {
            output.push(0x80 | ((unsigned >> 8) as u8));
            output.push(unsigned as u8);
        }
    }
}

pub struct HiFiDecoder {
    pub sample_rate: u32,
    pub channels: u8,
    pub bit_depth: u8,
}

impl HiFiDecoder {
    pub fn new(sample_rate: u32, channels: u8, bit_depth: u8) -> Self {
        Self {
            sample_rate,
            channels,
            bit_depth,
        }
    }

    pub fn decode(&self, encoded: &[u8]) -> Result<Vec<Sample>, String> {
        if encoded.len() < 2 {
            return Ok(vec![]);
        }

        let mut output = Vec::new();
        let mut pos = 0;

        if pos + 1 >= encoded.len() || encoded[pos] != 0xFF || encoded[pos+1] != 0xFE {
            return Err("Invalid frame sync".to_string());
        }
        pos += 2;

        while pos + 1 < encoded.len() {
            if encoded[pos] == 0xFF && encoded[pos+1] == 0xFF {
                break;
            }
            pos = self.decode_frame(&encoded, pos, &mut output)?;
        }

        Ok(output)
    }

    fn decode_frame(&self, encoded: &[u8], mut pos: usize, output: &mut Vec<Sample>) -> Result<usize, String> {
        if pos + 2 > encoded.len() {
            return Err("Incomplete frame size".to_string());
        }

        let frame_size = u16::from_le_bytes([encoded[pos], encoded[pos+1]]) as usize;
        pos += 2;

        for _ in 0..frame_size {
            if pos >= encoded.len() {
                return Err("Truncated frame data".to_string());
            }

            let (residue, new_pos) = self.decode_residue(encoded, pos)?;
            pos = new_pos;

            let prediction = if !output.is_empty() { output[output.len()-1] } else { 0 };
            let sample = prediction.wrapping_add(residue);
            output.push(sample);
        }

        Ok(pos)
    }

    fn decode_residue(&self, encoded: &[u8], mut pos: usize) -> Result<(i16, usize), String> {
        if pos >= encoded.len() {
            return Err("Unexpected end of data".to_string());
        }

        let byte = encoded[pos];
        pos += 1;

        let unsigned = if (byte & 0x80) == 0 {
            byte as u16
        } else {
            if pos >= encoded.len() {
                return Err("Unexpected end of data".to_string());
            }
            let next = encoded[pos];
            pos += 1;
            (((byte & 0x7F) as u16) << 8) | (next as u16)
        };

        let residue = if (unsigned & 1) == 0 {
            (unsigned >> 1) as i16
        } else {
            -(((unsigned >> 1) as i16) + 1)
        };

        Ok((residue, pos))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hifi_creation() {
        let encoder = HiFiEncoder::new(48000, 2, 16);
        let decoder = HiFiDecoder::new(48000, 2, 16);
        assert_eq!(encoder.sample_rate, 48000);
        assert_eq!(decoder.sample_rate, 48000);
    }

    #[test]
    fn test_hifi_empty_encode() {
        let encoder = HiFiEncoder::new(48000, 2, 16);
        let result = encoder.encode(&[]);
        assert!(result.is_ok());
    }
}
