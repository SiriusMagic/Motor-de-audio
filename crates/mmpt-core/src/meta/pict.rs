//! Bloques `PICT` (imágenes con rol) y `THMB` (miniatura lista para pintar). No críticos.
//!
//! Disposición: rol (1 byte: 0 portada, 1 contraportada, 2 artista) · tipo MIME (1 byte de longitud)
//! · tamaño de los datos (u32) · datos. `THMB` usa la misma disposición con rol 0.

use super::{put_str_u8, MetaError, Reader, Result};

pub const ROL_PORTADA: u8 = 0;
pub const ROL_CONTRAPORTADA: u8 = 1;
pub const ROL_ARTISTA: u8 = 2;

/// Miniatura: misma forma que una imagen.
pub type Thumbnail = Picture;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub role: u8,
    pub mime: String,
    pub data: Vec<u8>,
}

impl Picture {
    pub fn encode(&self) -> Result<Vec<u8>> {
        if self.role > ROL_ARTISTA {
            return Err(MetaError::Bad("rol de imagen"));
        }
        let len = u32::try_from(self.data.len()).map_err(|_| MetaError::TooLong("imagen"))?;
        let mut out = Vec::with_capacity(6 + self.mime.len() + self.data.len());
        out.push(self.role);
        put_str_u8(&mut out, &self.mime, "tipo MIME")?;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&self.data);
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let role = r.u8()?;
        if role > ROL_ARTISTA {
            return Err(MetaError::Bad("rol de imagen"));
        }
        let mime = r.str_u8()?;
        let n = r.u32()? as usize;
        let body = r.take(n)?.to_vec();
        if !r.is_done() {
            return Err(MetaError::Bad("bytes sobrantes en imagen"));
        }
        Ok(Picture { role, mime, data: body })
    }
}
