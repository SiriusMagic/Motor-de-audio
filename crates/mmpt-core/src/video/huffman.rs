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
    // (longitud, código) → símbolo. La longitud es parte de la clave: el código
    // «1» (1 bit) y el código «01» (2 bits) tienen el mismo valor numérico.
    reverse_codes: HashMap<(u8, u32), u16>,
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
        reverse_codes: &mut HashMap<(u8, u32), u16>,
    ) {
        if let Some(symbol) = node.symbol {
            let len = length.max(1);
            codes.insert(symbol, (code, len));
            reverse_codes.insert((len, code), symbol);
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
        // `bits` va alineado a la izquierda: los `len` bits altos son el código.
        // Desplazar `32 - len` (0..=31) deja exactamente esos bits, sin máscara
        // (una máscara `1 << 32` desbordaría con códigos de 32 bits).
        for len in 1..=32u8 {
            if *available_bits < len {
                break;
            }

            let code = bits >> (32 - len);
            if let Some(&symbol) = self.reverse_codes.get(&(len, code)) {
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
        let (_code1, len1) = table.encode(1).unwrap();
        let (_code4, len4) = table.encode(4).unwrap();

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

#[cfg(test)]
mod roundtrip_tests {
    use super::*;

    /// Decodifica `count` símbolos desde los bytes, con una ventana de 32 bits
    /// alineada a la izquierda (lo que espera `decode_symbol`).
    fn decode_all(table: &HuffmanTable, bytes: Vec<u8>, count: usize) -> Vec<u16> {
        let mut reader = BitReader::new(bytes);
        let mut out = Vec::new();
        let mut window: u32 = 0;
        let mut avail: u8 = 0;
        let mut eof = false;
        while out.len() < count {
            while avail <= 24 && !eof {
                match reader.read_bits(1) {
                    Some(b) => {
                        window |= b << (31 - avail);
                        avail += 1;
                    }
                    None => eof = true,
                }
            }
            let before = avail;
            let sym = table
                .decode_symbol(window, &mut avail)
                .expect("símbolo decodificable");
            let used = before - avail;
            window = if used >= 32 { 0 } else { window << used };
            out.push(sym);
        }
        out
    }

    #[test]
    fn mixed_symbols_roundtrip_through_bit_stream() {
        let freqs = vec![(10u16, 50), (20, 25), (30, 12), (40, 6), (50, 3), (60, 1)];
        let table = HuffmanTable::from_frequencies(&freqs);
        let message: Vec<u16> = vec![10, 10, 20, 60, 30, 10, 50, 40, 60, 60, 10, 20];

        let mut writer = BitWriter::new();
        for &s in &message {
            let (code, len) = table.encode(s).expect("símbolo en la tabla");
            writer.write_bits(code, len);
        }
        assert_eq!(decode_all(&table, writer.finish(), message.len()), message);
    }

    /// Caso de choque: con frecuencias (8, 1, 1) el código de 1 bit «1» y el de
    /// 2 bits «01» tienen el mismo valor numérico. Deben decodificarse bien.
    #[test]
    fn codes_with_same_value_but_different_length_do_not_collide() {
        let freqs = vec![(1u16, 8), (2, 1), (3, 1)];
        let table = HuffmanTable::from_frequencies(&freqs);
        let message: Vec<u16> = vec![1, 3, 1, 2, 3, 1, 1, 3];

        let mut writer = BitWriter::new();
        for &s in &message {
            let (code, len) = table.encode(s).expect("símbolo en la tabla");
            writer.write_bits(code, len);
        }
        assert_eq!(decode_all(&table, writer.finish(), message.len()), message);
    }

    /// Ninguna entrada debe provocar pánico, ni siquiera bytes sin sentido.
    #[test]
    fn garbage_input_does_not_panic() {
        let table = get_ac_table_luma();
        for seed in 0u32..64 {
            let bytes: Vec<u8> = (0..16)
                .map(|i| (seed.wrapping_mul(2654435761).wrapping_add(i * 97) >> 3) as u8)
                .collect();
            let mut window = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let mut avail = 32u8;
            let _ = table.decode_symbol(window, &mut avail);
            window = window.rotate_left(7);
            let _ = table.decode_symbol(window, &mut 1u8);
        }
    }
}
