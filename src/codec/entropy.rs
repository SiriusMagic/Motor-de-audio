//! Entropy coding - Rice/Golomb encoding for residuals

/// Rice code parameter
#[derive(Debug, Clone, Copy)]
pub struct RiceParam {
    /// Number of bits for binary part
    pub k: u8,
}

impl RiceParam {
    /// Create new Rice parameter
    pub fn new(k: u8) -> Self {
        assert!(k < 32);
        Self { k }
    }

    /// Optimal k for value
    pub fn optimal(values: &[u32]) -> Self {
        if values.is_empty() {
            return Self { k: 0 };
        }

        let mean: f32 = values.iter().map(|v| *v as f32).sum::<f32>() / values.len() as f32;
        let k = (mean.log2()).max(0.0).min(31.0) as u8;
        Self { k }
    }

    /// Encode value with Rice coding
    pub fn encode(&self, value: u32) -> Vec<bool> {
        let q = value >> self.k;
        let r = value & ((1u32 << self.k) - 1);

        let mut bits = Vec::new();

        // Unary code (q ones + zero)
        for _ in 0..q {
            bits.push(true);
        }
        bits.push(false);

        // Binary code (r with k bits)
        for i in (0..self.k).rev() {
            bits.push((r >> i) & 1 == 1);
        }

        bits
    }

    /// Decode value with Rice coding
    pub fn decode(&self, bits: &mut std::iter::Peekable<std::vec::IntoIter<bool>>) -> Option<u32> {
        let mut q = 0u32;

        // Unary code (count ones until zero)
        while bits.peek() == Some(&true) {
            bits.next();
            q += 1;
        }

        // Check for separator zero
        if bits.next() != Some(false) && bits.peek().is_some() {
            return None; // Invalid - expected zero separator or end
        }

        // Binary code (read k bits)
        let mut r = 0u32;
        for i in (0..self.k).rev() {
            match bits.next() {
                Some(true) => r |= 1u32 << i,
                Some(false) => {},
                None => break, // End of bits, treat as 0
            }
        }

        Some((q << self.k) | r)
    }
}

/// Entropy encoder with Rice coding
pub struct EntropyEncoder {
    bits: Vec<bool>,
    rice: RiceParam,
}

impl EntropyEncoder {
    /// Create new entropy encoder
    pub fn new() -> Self {
        Self {
            bits: Vec::new(),
            rice: RiceParam::new(2),
        }
    }

    /// Set Rice parameter
    pub fn set_rice_param(&mut self, rice: RiceParam) {
        self.rice = rice;
    }

    /// Encode value with Rice coding
    pub fn encode(&mut self, value: u32) {
        let encoded = self.rice.encode(value);
        self.bits.extend_from_slice(&encoded);
    }

    /// Get encoded bitstream (8-bit aligned)
    pub fn finish(self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for chunk in self.bits.chunks(8) {
            let mut byte = 0u8;
            for (i, &bit) in chunk.iter().enumerate() {
                if bit {
                    byte |= 1u8 << (7 - i);
                }
            }
            bytes.push(byte);
        }
        bytes
    }
}

/// Entropy decoder with Rice coding
pub struct EntropyDecoder {
    bits: Vec<bool>,
    pos: usize,
    rice: RiceParam,
}

impl EntropyDecoder {
    /// Create new entropy decoder
    pub fn new(data: &[u8], rice: RiceParam) -> Self {
        let mut bits = Vec::new();
        for byte in data {
            for i in 0..8 {
                bits.push((byte >> (7 - i)) & 1 == 1);
            }
        }
        Self {
            bits,
            pos: 0,
            rice,
        }
    }

    /// Decode next value
    pub fn decode(&mut self) -> Option<u32> {
        let mut bits_iter = self.bits[self.pos..].iter().copied().collect::<Vec<_>>().into_iter().peekable();
        let result = self.rice.decode(&mut bits_iter);

        // Calculate how many bits were consumed
        let remaining = bits_iter.count();
        let consumed = (self.bits.len() - self.pos) - remaining;
        self.pos += consumed;

        result
    }

    /// Remaining bits
    pub fn remaining(&self) -> usize {
        self.bits.len() - self.pos
    }
}

impl Default for EntropyEncoder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rice_encoding() {
        let rice = RiceParam::new(2);
        let encoded = rice.encode(5);
        assert!(!encoded.is_empty());
    }

    #[test]
    fn test_entropy_roundtrip() {
        let mut encoder = EntropyEncoder::new();
        encoder.encode(5);
        encoder.encode(10);
        let bitstream = encoder.finish();

        let rice = RiceParam::new(2);
        let mut decoder = EntropyDecoder::new(&bitstream, rice);
        assert_eq!(decoder.decode(), Some(5));
        assert_eq!(decoder.decode(), Some(10));
    }

    #[test]
    fn test_optimal_rice() {
        let values = vec![1, 2, 3, 4, 5, 100, 200];
        let _rice = RiceParam::optimal(&values);
    }
}
