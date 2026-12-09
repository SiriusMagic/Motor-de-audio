//! Huffman Coding para GOSBIN-Video
//! Compresión de símbolos DC/AC sin pérdida

use std::collections::{BinaryHeap, HashMap};
use std::cmp::Ordering;

#[derive(Clone, Eq, PartialEq)]
struct HuffmanNode {
    frequency: usize,
    symbol: Option<u16>,
    left: Option<Box<HuffmanNode>>,
    right: Option<Box<HuffmanNode>>,
}

impl Ord for HuffmanNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.frequency.cmp(&self.frequency) // Min-heap (invertido)
    }
}

impl PartialOrd for HuffmanNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Tabla Huffman (símbolo → código binario)
#[derive(Debug, Clone)]
pub struct HuffmanTable {
    codes: HashMap<u16, (u32, u8)>, // símbolo → (código, longitud bits)
    reverse_codes: HashMap<u32, (u16, u8)>, // código → (símbolo, longitud bits)
}

impl HuffmanTable {
    /// Crear tabla Huffman desde frecuencias de símbolos
    pub fn from_frequencies(frequencies: &[(u16, usize)]) -> Self {
        if frequencies.is_empty() {
            return Self {
                codes: HashMap::new(),
                reverse_codes: HashMap::new(),
            };
        }

        // Crear nodos iniciales
        let mut heap: BinaryHeap<HuffmanNode> = frequencies
            .iter()
            .map(|(symbol, freq)| HuffmanNode {
                frequency: *freq,
                symbol: Some(*symbol),
                left: None,
                right: None,
            })
            .collect();

        // Construir árbol Huffman
        while heap.len() > 1 {
            let left = heap.pop().unwrap();
            let right = heap.pop().unwrap();

            let parent = HuffmanNode {
                frequency: left.frequency + right.frequency,
                symbol: None,
                left: Some(Box::new(left)),
                right: Some(Box::new(right)),
            };

            heap.push(parent);
        }

        let tree = heap.pop().unwrap();

        // Generar códigos desde árbol
        let mut codes = HashMap::new();
        let mut reverse_codes = HashMap::new();
        Self::generate_codes(&tree, 0, 0, &mut codes, &mut reverse_codes);

        HuffmanTable { codes, reverse_codes }
    }

    fn generate_codes(
        node: &HuffmanNode,
        code: u32,
        length: u8,
        codes: &mut HashMap<u16, (u32, u8)>,
        reverse_codes: &mut HashMap<u32, (u16, u8)>,
    ) {
        if let Some(symbol) = node.symbol {
            codes.insert(symbol, (code, length.max(1)));
            reverse_codes.insert(code, (symbol, length.max(1)));
            return;
        }

        if let Some(ref left) = node.left {
            Self::generate_codes(left, code << 1, length + 1, codes, reverse_codes);
        }

        if let Some(ref right) = node.right {
            Self::generate_codes(right, (code << 1) | 1, length + 1, codes, reverse_codes);
        }
    }

    /// Codificar símbolo a bits
    pub fn encode(&self, symbol: u16) -> Option<(u32, u8)> {
        self.codes.get(&symbol).copied()
    }

    /// Decodificar bits a símbolo
    pub fn decode_symbol(&self, bits: u32, available_bits: &mut u8) -> Option<u16> {
        for len in 1..=32 {
            if *available_bits < len {
                break;
            }

            let code = (bits >> (32 - len)) & ((1 << len) - 1);
            if let Some(&(symbol, _)) = self.reverse_codes.get(&code) {
                *available_bits -= len;
                return Some(symbol);
            }
        }
        None
    }
}

/// Compresor de bits con buffer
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

    /// Finalizar y obtener bytes
    pub fn finish(mut self) -> Vec<u8> {
        if self.bit_position > 0 {
            self.current_byte <<= 8 - self.bit_position;
            self.bytes.push(self.current_byte);
        }
        self.bytes
    }

    /// Obtener bytes actuales (sin finalizar)
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// Decompressor de bits con buffer
pub struct BitReader {
    bytes: Vec<u8>,
    byte_position: usize,
    bit_position: u8,
}

impl BitReader {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            bytes: data,
            byte_position: 0,
            bit_position: 0,
        }
    }

    /// Leer N bits
    pub fn read_bits(&mut self, num_bits: u8) -> Option<u32> {
        let mut result = 0u32;

        for _ in 0..num_bits {
            if self.byte_position >= self.bytes.len() {
                return None;
            }

            let byte = self.bytes[self.byte_position];
            let bit = ((byte >> (7 - self.bit_position)) & 1) as u32;

            result = (result << 1) | bit;
            self.bit_position += 1;

            if self.bit_position == 8 {
                self.bit_position = 0;
                self.byte_position += 1;
            }
        }

        Some(result)
    }
}

/// Tabla DC predefinida para luminancia (JPEG estándar)
pub fn get_dc_table_luma() -> HuffmanTable {
    // DC values: valor anterior - valor actual (diferencia)
    // Frecuencias simplificadas para demo
    let frequencies = vec![
        (0x00, 24), (0x01, 24), (0x02, 20), (0x03, 16), (0x04, 14),
        (0x05, 10), (0x06, 8), (0x07, 6), (0x08, 4), (0x09, 2),
        (0x0A, 1),
    ];
    HuffmanTable::from_frequencies(&frequencies)
}

/// Tabla AC predefinida para luminancia
pub fn get_ac_table_luma() -> HuffmanTable {
    // AC: (run_length, amplitude_category)
    // Símbolos 0x00 = EOB, 0x01-0xF0 = AC coefficients
    let mut frequencies = Vec::new();

    frequencies.push((0x00, 100)); // EOB (End of Block) - muy frecuente

    // Run-length / Magnitude combinations
    for run in 0..16 {
        for magnitude in 1..=10 {
            let symbol = (run << 4) | magnitude;
            frequencies.push((symbol, 10));
        }
    }

    HuffmanTable::from_frequencies(&frequencies)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_huffman_table_creation() {
        let frequencies = vec![(1u16, 10), (2u16, 5), (3u16, 2), (4u16, 1)];
        let table = HuffmanTable::from_frequencies(&frequencies);

        // Símbolos más frecuentes deben tener códigos más cortos
        let (code1, len1) = table.encode(1).unwrap();
        let (code4, len4) = table.encode(4).unwrap();

        assert!(len1 <= len4);
    }

    #[test]
    fn test_bit_writer_reader() {
        let mut writer = BitWriter::new();

        // Escribir 8 bits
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

    #[test]
    fn test_dc_huffman_coding() {
        let table = get_dc_table_luma();

        // Codificar algunos símbolos
        let (code, len) = table.encode(0).unwrap();
        assert!(len <= 32);

        // Roundtrip: codificar → decodificar
        let mut writer = BitWriter::new();
        writer.write_bits(code, len);
        let bytes = writer.finish();

        let mut reader = BitReader::new(bytes);
        if let Some(bits) = reader.read_bits(len) {
            let encoded_bits = code << (32 - len);
            assert_eq!(bits << (32 - len), encoded_bits);
        }
    }
}
