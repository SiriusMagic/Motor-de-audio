//! Escritura y lectura de bits, en orden MSB primero.

use super::GsbError;

/// Escribe bits en un `Vec<u8>`.
#[derive(Default)]
pub struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitWriter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Escribe los `count` bits bajos de `value` (0..=32 bits).
    pub fn put(&mut self, value: u64, count: u32) {
        debug_assert!(count <= 32);
        if count == 0 {
            return;
        }
        let masked = value & ((1u64 << count) - 1);
        self.acc = (self.acc << count) | masked;
        self.n += count;
        while self.n >= 8 {
            self.n -= 8;
            self.out.push((self.acc >> self.n) as u8);
        }
        self.acc &= (1u64 << self.n) - 1;
    }

    /// Escribe `value` con signo, en `count` bits de complemento a dos.
    pub fn put_signed(&mut self, value: i64, count: u32) {
        self.put(value as u64, count);
    }

    /// Escribe `zeros` ceros seguidos de un uno (código unario).
    pub fn put_unary(&mut self, zeros: u64) {
        let mut left = zeros;
        while left >= 32 {
            self.put(0, 32);
            left -= 32;
        }
        self.put(1, left as u32 + 1);
    }

    /// Rellena con ceros hasta el byte siguiente y devuelve los bytes.
    /// Bits escritos hasta ahora (incluye los pendientes en el acumulador).
    pub fn bit_len(&self) -> u64 {
        self.out.len() as u64 * 8 + self.n as u64
    }

    /// Añade al final los `bits` primeros bits de `bytes` (MSB primero), como si se hubieran escrito aquí.
    pub fn append(&mut self, bytes: &[u8], bits: u64) {
        debug_assert!(bits <= bytes.len() as u64 * 8);
        let whole = (bits / 8) as usize;
        if self.n == 0 {
            self.out.extend_from_slice(&bytes[..whole]);
        } else {
            let mut chunks = bytes[..whole].chunks_exact(4);
            for c in &mut chunks {
                self.put(u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as u64, 32);
            }
            for &b in chunks.remainder() {
                self.put(b as u64, 8);
            }
        }
        let rest = (bits % 8) as u32;
        if rest > 0 {
            self.put((bytes[whole] >> (8 - rest)) as u64, rest);
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc << (8 - self.n)) as u8);
        }
        self.out
    }
}

/// Lee bits de un slice. Nunca entra en pánico: un final inesperado es un error.
pub struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, bit: 0 }
    }

    pub fn get(&mut self, count: u32) -> Result<u64, GsbError> {
        let mut value = 0u64;
        for _ in 0..count {
            let byte = *self.data.get(self.pos).ok_or(GsbError::Truncated)?;
            let b = (byte >> (7 - self.bit)) & 1;
            value = (value << 1) | b as u64;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                self.pos += 1;
            }
        }
        Ok(value)
    }

    /// Lee `count` bits con signo (complemento a dos).
    pub fn get_signed(&mut self, count: u32) -> Result<i64, GsbError> {
        if count == 0 {
            return Ok(0);
        }
        let raw = self.get(count)?;
        let shift = 64 - count;
        Ok(((raw << shift) as i64) >> shift)
    }

    /// Cuenta ceros hasta el primer uno (y lo consume), con tope de seguridad.
    pub fn get_unary(&mut self, limit: u64) -> Result<u64, GsbError> {
        let mut zeros = 0u64;
        loop {
            if self.get(1)? == 1 {
                return Ok(zeros);
            }
            zeros += 1;
            if zeros > limit {
                return Err(GsbError::Corrupt("código unario demasiado largo"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_mixed_widths() {
        let mut w = BitWriter::new();
        w.put(0b101, 3);
        w.put_signed(-5, 7);
        w.put_unary(40);
        w.put(0xDEAD_BEEF, 32);
        let bytes = w.finish();
        let mut r = BitReader::new(&bytes);
        assert_eq!(r.get(3).unwrap(), 0b101);
        assert_eq!(r.get_signed(7).unwrap(), -5);
        assert_eq!(r.get_unary(100).unwrap(), 40);
        assert_eq!(r.get(32).unwrap(), 0xDEAD_BEEF);
    }

    #[test]
    fn truncated_input_is_an_error() {
        let mut r = BitReader::new(&[0xFF]);
        assert_eq!(r.get(9), Err(GsbError::Truncated));
    }

    #[test]
    fn append_es_lo_mismo_que_escribir_aqui() {
        // Trozos de largos raros, para que las uniones caigan a mitad de byte.
        let pieces: Vec<Vec<(u64, u32)>> = (0..9u64)
            .map(|p| (0..(p * 7 + 3)).map(|i| ((i * 2654435761 + p) & 0xFFFF_FFFF, ((i + p) % 33) as u32)).collect())
            .collect();
        let mut direct = BitWriter::new();
        let mut joined = BitWriter::new();
        for piece in &pieces {
            let mut part = BitWriter::new();
            for &(v, n) in piece {
                direct.put(v, n);
                part.put(v, n);
            }
            let bits = part.bit_len();
            joined.append(&part.finish(), bits);
            assert_eq!(joined.bit_len(), direct.bit_len());
        }
        assert_eq!(joined.finish(), direct.finish());
    }
}
