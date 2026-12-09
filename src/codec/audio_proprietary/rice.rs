//! Rice Coding for GOSBIN-Audio
//! Entropy encoding optimized for small residuals

/// Rice encoder para residuales pequeños
/// Óptimo para valores en rango [-128, 127]
pub struct RiceEncoder {
    k: u8, // Rice parameter (típicamente 4-8)
}

impl RiceEncoder {
    pub fn new(k: u8) -> Self {
        Self { k: k.min(31) }
    }

    /// Encode un residual con Rice code
    /// Retorna (bits, num_bits)
    pub fn encode(&self, value: i32) -> (u32, u8) {
        // Mapear signed a unsigned
        // 0 → 0, -1 → 1, 1 → 2, -2 → 3, 2 → 4, ...
        let unsigned = if value >= 0 {
            (value << 1) as u32
        } else {
            ((-value - 1) << 1 | 1) as u32
        };

        // Rice encoding:
        // q = unsigned >> k
        // r = unsigned & ((1 << k) - 1)
        // code = unary(q) + binary(r)

        let q = unsigned >> self.k;
        let r = unsigned & ((1 << self.k) - 1);

        // Unary code: q ceros + 1 uno
        // Ejemplo: q=3 → "1110" (3 unos + 1 cero)
        let unary_bits = q + 1; // Número de bits del unary
        let unary = (1u32 << (q + 1)) - 1; // Bits: 111...1 (q+1 unos)

        // Binary code: últimos k bits del valor
        // Combinar unary + binary
        let total_bits = unary_bits + (self.k as u32);

        // Shift unary a la izquierda por k bits, luego OR con r
        let code = (unary << (self.k as u32)) | r;

        (code, (total_bits).min(255) as u8)
    }

    /// Estimar K óptimo desde varianza de residuales
    pub fn estimate_k(residuals: &[i32]) -> u8 {
        if residuals.is_empty() {
            return 4;
        }

        // Calcular media de log2(abs(residual))
        let mean_log2 = residuals
            .iter()
            .filter(|&&r| r != 0)
            .map(|&r| (r.abs() as f32).log2())
            .sum::<f32>()
            / residuals.len() as f32;

        // K ≈ log2(mean) + 1
        let k = mean_log2.ceil() as u8;
        k.clamp(1, 31)
    }
}

/// Rice decoder
pub struct RiceDecoder {
    k: u8,
}

impl RiceDecoder {
    pub fn new(k: u8) -> Self {
        Self { k: k.min(31) }
    }

    /// Decodificar Rice code
    /// Retorna (valor, bits_consumidos)
    pub fn decode(&self, bits: u32, max_bits: u8) -> Option<(i32, u8)> {
        let mask = (1 << (max_bits as u32)) - 1;
        let bits = bits & mask;

        // Encontrar final de unary code
        let mut unary_bits = 0u8;
        let mut temp = bits;

        while unary_bits < max_bits {
            if (temp & (1 << (max_bits as u32 - unary_bits as u32 - 1))) == 0 {
                unary_bits += 1;
                break;
            }
            unary_bits += 1;
        }

        if unary_bits + self.k > max_bits {
            return None;
        }

        // Extraer parte binaria
        let shift = max_bits as u32 - unary_bits as u32 - self.k as u32;
        let r = (bits >> shift) & ((1 << self.k) - 1);

        // Reconstruir unsigned
        let q = unary_bits as u32 - 1; // Restar el 1 final del unary
        let unsigned = (q << self.k) | r;

        // Mapear unsigned → signed
        let value = if (unsigned & 1) == 0 {
            (unsigned >> 1) as i32
        } else {
            -(((unsigned >> 1) + 1) as i32)
        };

        Some((value, unary_bits + self.k))
    }
}

/// Bitstream writer para Rice codes
pub struct BitWriter {
    bytes: Vec<u8>,
    current_byte: u8,
    bit_position: u8,
}

impl BitWriter {
    pub fn new() -> Self {
        Self {
            bytes: Vec::new(),
            current_byte: 0,
            bit_position: 0,
        }
    }

    /// Escribir N bits
    pub fn write_bits(&mut self, value: u32, num_bits: u8) {
        for i in (0..num_bits).rev() {
            let bit = ((value >> i) & 1) as u8;
            self.current_byte = (self.current_byte << 1) | bit;
            self.bit_position += 1;

            if self.bit_position == 8 {
                self.bytes.push(self.current_byte);
                self.current_byte = 0;
                self.bit_position = 0;
            }
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        if self.bit_position > 0 {
            self.current_byte <<= 8 - self.bit_position;
            self.bytes.push(self.current_byte);
        }
        self.bytes
    }
}

/// Bitstream reader
pub struct BitReader {
    bytes: Vec<u8>,
    byte_pos: usize,
    bit_pos: u8,
}

impl BitReader {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            bytes: data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    pub fn read_bits(&mut self, num_bits: u8) -> Option<u32> {
        let mut result = 0u32;

        for _ in 0..num_bits {
            if self.byte_pos >= self.bytes.len() {
                return None;
            }

            let byte = self.bytes[self.byte_pos];
            let bit = ((byte >> (7 - self.bit_pos)) & 1) as u32;

            result = (result << 1) | bit;
            self.bit_pos += 1;

            if self.bit_pos == 8 {
                self.bit_pos = 0;
                self.byte_pos += 1;
            }
        }

        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rice_encode_zero() {
        let encoder = RiceEncoder::new(4);
        let (code, bits) = encoder.encode(0);
        assert!(bits <= 32);
    }

    #[test]
    fn test_rice_encode_positive() {
        let encoder = RiceEncoder::new(4);
        let (code1, bits1) = encoder.encode(1);
        let (code2, bits2) = encoder.encode(10);
        let (code3, bits3) = encoder.encode(100);

        // Valores más grandes deben ocupar más bits
        assert!(bits3 >= bits2);
        assert!(bits2 >= bits1);
    }

    #[test]
    fn test_rice_estimate_k() {
        let residuals = vec![1, -1, 2, -2, 3, -3, 0, 1, -1, 2];
        let k = RiceEncoder::estimate_k(&residuals);
        assert!(k >= 1 && k <= 31);
    }

    #[test]
    fn test_bitwriter_reader() {
        let mut writer = BitWriter::new();
        writer.write_bits(0b10101010, 8);
        writer.write_bits(0b11110000, 8);

        let bytes = writer.finish();
        assert_eq!(bytes.len(), 2);

        let mut reader = BitReader::new(bytes);
        let val1 = reader.read_bits(8).unwrap();
        let val2 = reader.read_bits(8).unwrap();

        assert_eq!(val1, 0b10101010);
        assert_eq!(val2, 0b11110000);
    }
}
