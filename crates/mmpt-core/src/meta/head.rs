//! Bloque `HEAD`: ficha rápida (crítico). Tamaño fijo de 1024 bytes, dentro de los primeros 4 KB.
//!
//! Disposición (little endian):
//! - 0: versión (1) · 4..8: máscara de módulos presentes (u32)
//! - 8..16: duración en muestras por canal (u64) · 16..20: Hz (u32) · 20: canales · 21: bits
//! - 22..24: año (u16) · 24..26: id de género (u16) · 26..29: idioma (3 letras)
//! - 32..288: título · 288..544: artista · 544..800: álbum. Cada campo: 1 byte de longitud y hasta 255 bytes UTF-8.
//! - 800..1024: reservado, a cero.

use super::{put_str_u8, MetaError, Reader, Result};

/// Longitud fija del bloque HEAD.
pub const LEN: usize = 1024;
/// Versión del bloque.
pub const VERSION: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Head {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_frames: u64,
    pub sample_rate: u32,
    pub channels: u8,
    pub bits: u8,
    pub year: u16,
    pub genre_id: u16,
    pub lang: [u8; 3],
    pub modules: u32,
}

impl Head {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut out = vec![0u8; LEN];
        out[0] = VERSION;
        out[4..8].copy_from_slice(&self.modules.to_le_bytes());
        out[8..16].copy_from_slice(&self.duration_frames.to_le_bytes());
        out[16..20].copy_from_slice(&self.sample_rate.to_le_bytes());
        out[20] = self.channels;
        out[21] = self.bits;
        out[22..24].copy_from_slice(&self.year.to_le_bytes());
        out[24..26].copy_from_slice(&self.genre_id.to_le_bytes());
        out[26..29].copy_from_slice(&self.lang);
        for (campo, inicio) in [(&self.title, 32usize), (&self.artist, 288), (&self.album, 544)] {
            let mut tmp = Vec::new();
            put_str_u8(&mut tmp, campo, "campo de HEAD")?;
            out[inicio..inicio + tmp.len()].copy_from_slice(&tmp);
        }
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() != LEN {
            return Err(MetaError::Bad("longitud de HEAD"));
        }
        if data[0] != VERSION {
            return Err(MetaError::Bad("versión de HEAD"));
        }
        let mut r = Reader::new(data);
        r.take(4)?;
        let modules = r.u32()?;
        let duration_frames = r.u64()?;
        let sample_rate = r.u32()?;
        let channels = r.u8()?;
        let bits = r.u8()?;
        let year = r.u16()?;
        let genre_id = r.u16()?;
        let l = r.take(3)?;
        let lang = [l[0], l[1], l[2]];
        let mut campos = [String::new(), String::new(), String::new()];
        for (i, inicio) in [32usize, 288, 544].into_iter().enumerate() {
            let mut rc = Reader::new(&data[inicio..inicio + 256]);
            campos[i] = rc.str_u8()?;
        }
        if channels == 0 || channels > 8 {
            return Err(MetaError::Bad("canales"));
        }
        let [title, artist, album] = campos;
        Ok(Head { title, artist, album, duration_frames, sample_rate, channels, bits, year, genre_id, lang, modules })
    }
}
