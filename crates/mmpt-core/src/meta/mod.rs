//! Módulos de bloque de MMPT v2 (fase 2 de `FUTURO.md` §8.5).
//!
//! Cada módulo codifica y decodifica sus propios bytes. Toda lectura se comprueba contra el
//! tamaño disponible: nunca hay `panic`, y los textos deben ser UTF-8 válido.

pub mod hash;
pub mod head;
pub mod loud;
pub mod lyrc;
pub mod orig;
pub mod pict;
pub mod seek;
pub mod tags;
pub mod trak;

/// Error al codificar o decodificar un módulo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MetaError {
    /// Los datos terminan antes de lo que el módulo necesita.
    Truncated,
    /// Un texto no es UTF-8 válido.
    BadUtf8,
    /// Un texto o una lista es demasiado grande para su campo.
    TooLong(&'static str),
    /// Un valor no cuadra con el formato.
    Bad(&'static str),
}

impl std::fmt::Display for MetaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MetaError::Truncated => write!(f, "bloque truncado"),
            MetaError::BadUtf8 => write!(f, "texto no UTF-8"),
            MetaError::TooLong(m) => write!(f, "demasiado largo: {m}"),
            MetaError::Bad(m) => write!(f, "valor inválido: {m}"),
        }
    }
}

impl std::error::Error for MetaError {}

pub type Result<T> = std::result::Result<T, MetaError>;

/// Lector con comprobación de límites. Ningún método entra en pánico.
pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }

    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(MetaError::Truncated)?;
        let s = self.data.get(self.pos..end).ok_or(MetaError::Truncated)?;
        self.pos = end;
        Ok(s)
    }

    pub(crate) fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    pub(crate) fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }

    pub(crate) fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    /// Texto con longitud de 1 byte.
    pub(crate) fn str_u8(&mut self) -> Result<String> {
        let n = self.u8()? as usize;
        utf8(self.take(n)?)
    }

    /// Texto con longitud de 2 bytes.
    pub(crate) fn str_u16(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        utf8(self.take(n)?)
    }

    pub(crate) fn is_done(&self) -> bool {
        self.pos == self.data.len()
    }
}

/// Escribe un texto con longitud de 1 byte (máximo 255 bytes).
pub(crate) fn put_str_u8(out: &mut Vec<u8>, s: &str, what: &'static str) -> Result<()> {
    let b = s.as_bytes();
    let n = u8::try_from(b.len()).map_err(|_| MetaError::TooLong(what))?;
    out.push(n);
    out.extend_from_slice(b);
    Ok(())
}

/// Escribe un texto con longitud de 2 bytes (máximo 65535 bytes).
pub(crate) fn put_str_u16(out: &mut Vec<u8>, s: &str, what: &'static str) -> Result<()> {
    let b = s.as_bytes();
    let n = u16::try_from(b.len()).map_err(|_| MetaError::TooLong(what))?;
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(b);
    Ok(())
}

fn utf8(b: &[u8]) -> Result<String> {
    std::str::from_utf8(b).map(str::to_owned).map_err(|_| MetaError::BadUtf8)
}
