//! Bloque `TAGS`: etiquetas clave-valor en UTF-8 (no crítico).
//!
//! Disposición: número de entradas (u16) y, por cada una, clave (1 byte de longitud, 1..=255 bytes)
//! y valor (2 bytes de longitud, hasta 65535 bytes). Las claves se guardan tal cual se reciben.

use super::{put_str_u16, put_str_u8, MetaError, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tags {
    pub entries: Vec<(String, String)>,
}

impl Tags {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let n = u16::try_from(self.entries.len()).map_err(|_| MetaError::TooLong("número de etiquetas"))?;
        let mut out = Vec::new();
        out.extend_from_slice(&n.to_le_bytes());
        for (k, v) in &self.entries {
            if k.is_empty() {
                return Err(MetaError::Bad("clave vacía"));
            }
            put_str_u8(&mut out, k, "clave")?;
            put_str_u16(&mut out, v, "valor")?;
        }
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let n = r.u16()? as usize;
        let mut entries = Vec::with_capacity(n.min(256));
        for _ in 0..n {
            let k = r.str_u8()?;
            if k.is_empty() {
                return Err(MetaError::Bad("clave vacía"));
            }
            let v = r.str_u16()?;
            entries.push((k, v));
        }
        if !r.is_done() {
            return Err(MetaError::Bad("bytes sobrantes en TAGS"));
        }
        Ok(Tags { entries })
    }
}
