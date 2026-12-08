//! Entropy coding (Huffman-like compression)

/// Entropy encoder for bitstream compression
pub struct EntropyEncoder {
    output: Vec<u8>,
}

impl EntropyEncoder {
    /// Create new entropy encoder
    pub fn new() -> Self {
        Self {
            output: Vec::new(),
        }
    }

    /// Encode value with variable-length code
    pub fn encode(&mut self, value: u32) {
        // Placeholder: simple variable-length encoding
        let bytes = value.to_le_bytes();
        self.output.extend_from_slice(&bytes);
    }

    /// Get encoded bitstream
    pub fn finish(self) -> Vec<u8> {
        self.output
    }
}

/// Entropy decoder for bitstream decompression
pub struct EntropyDecoder<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> EntropyDecoder<'a> {
    /// Create new entropy decoder
    pub fn new(input: &'a [u8]) -> Self {
        Self { input, pos: 0 }
    }

    /// Decode next value
    pub fn decode(&mut self) -> Option<u32> {
        if self.pos + 4 > self.input.len() {
            return None;
        }
        let bytes = [
            self.input[self.pos],
            self.input[self.pos + 1],
            self.input[self.pos + 2],
            self.input[self.pos + 3],
        ];
        self.pos += 4;
        Some(u32::from_le_bytes(bytes))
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
    fn test_entropy_roundtrip() {
        let mut encoder = EntropyEncoder::new();
        encoder.encode(42);
        let bitstream = encoder.finish();

        let mut decoder = EntropyDecoder::new(&bitstream);
        let value = decoder.decode();
        assert_eq!(value, Some(42));
    }
}
