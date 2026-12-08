//! Especificación del formato MMPT2 (Audio) con módulos incrustados

use crate::errors::{Error, Result};
use std::io::{Read, Write};

/// Magic number para archivos MMPT2
pub const MMPT_MAGIC: &[u8; 4] = b"MMPT";

/// Versión del formato MMPT2
pub const MMPT_VERSION: u8 = 0x02;

/// Tamaño del header MMPT2 en bytes
pub const HEADER_SIZE: usize = 64;

/// Flags de módulos en el header (u16)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleFlags(u16);

impl ModuleFlags {
    pub fn new() -> Self {
        Self(0)
    }

    pub fn has_cover(&self) -> bool {
        (self.0 & 0x0001) != 0
    }

    pub fn set_cover(&mut self, value: bool) {
        if value {
            self.0 |= 0x0001;
        } else {
            self.0 &= !0x0001;
        }
    }

    pub fn has_lyrics(&self) -> bool {
        (self.0 & 0x0002) != 0
    }

    pub fn set_lyrics(&mut self, value: bool) {
        if value {
            self.0 |= 0x0002;
        } else {
            self.0 &= !0x0002;
        }
    }

    pub fn has_metadata(&self) -> bool {
        (self.0 & 0x0004) != 0
    }

    pub fn set_metadata(&mut self, value: bool) {
        if value {
            self.0 |= 0x0004;
        } else {
            self.0 &= !0x0004;
        }
    }

    pub fn has_extended_metadata(&self) -> bool {
        (self.0 & 0x0008) != 0
    }

    pub fn set_extended_metadata(&mut self, value: bool) {
        if value {
            self.0 |= 0x0008;
        } else {
            self.0 &= !0x0008;
        }
    }

    pub fn as_u16(&self) -> u16 {
        self.0
    }

    pub fn from_u16(value: u16) -> Self {
        Self(value)
    }
}

impl Default for ModuleFlags {
    fn default() -> Self {
        Self::new()
    }
}

/// Header del archivo MMPT2 (64 bytes)
#[derive(Debug, Clone)]
pub struct Mmpt2Header {
    // Bytes 0-3: Magic
    // Byte 4: Version
    // Byte 5: Compression Mode
    pub compression_mode: u8,
    // Bytes 6-9: Sample Rate (u32 LE)
    pub sample_rate: u32,
    // Byte 10: Channels
    pub channels: u8,
    // Byte 11: Bit Depth
    pub bit_depth: u8,
    // Bytes 12-15: Duration in ms (u32 LE)
    pub duration_ms: u32,
    // Bytes 16-17: Module Flags (u16 LE)
    pub module_flags: ModuleFlags,
    // Bytes 18-21: Audio Frame Count (u32 LE)
    pub frame_count: u32,
    // Bytes 22-29: Offset to Audio Data (u64 LE)
    pub audio_data_offset: u64,
    // Bytes 30-37: Offset to Cover Module (u64 LE)
    pub cover_offset: u64,
    // Bytes 38-45: Offset to Lyrics Module (u64 LE)
    pub lyrics_offset: u64,
    // Bytes 46-53: Offset to Metadata Module (u64 LE)
    pub metadata_offset: u64,
    // Bytes 54-61: Offset to Extended Metadata (u64 LE)
    pub extended_metadata_offset: u64,
    // Bytes 62-63: Header CRC32 (u32 LE) - pero solo 2 bytes? No, son 4 en posición 60-63
    // Reajustando: último campo es CRC32 de 4 bytes
    pub header_crc: u32,
}

impl Mmpt2Header {
    /// Crear un nuevo header
    pub fn new() -> Self {
        Self {
            compression_mode: 0x01, // Balanceado por defecto
            sample_rate: 44100,
            channels: 2,
            bit_depth: 16,
            duration_ms: 0,
            module_flags: ModuleFlags::new(),
            frame_count: 0,
            audio_data_offset: HEADER_SIZE as u64,
            cover_offset: 0,
            lyrics_offset: 0,
            metadata_offset: 0,
            extended_metadata_offset: 0,
            header_crc: 0,
        }
    }

    /// Leer header desde un reader
    pub fn read_from<R: Read>(reader: &mut R) -> Result<Self> {
        let mut buf = [0u8; HEADER_SIZE];
        reader.read_exact(&mut buf)?;

        // Validar magic
        if &buf[0..4] != MMPT_MAGIC {
            return Err(Error::InvalidMagic);
        }

        // Validar versión
        let version = buf[4];
        if version != MMPT_VERSION {
            return Err(Error::UnsupportedVersion(version));
        }

        let compression_mode = buf[5];
        let sample_rate = u32::from_le_bytes([buf[6], buf[7], buf[8], buf[9]]);
        let channels = buf[10];
        let bit_depth = buf[11];
        let duration_ms = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let module_flags = ModuleFlags::from_u16(u16::from_le_bytes([buf[16], buf[17]]));
        let frame_count = u32::from_le_bytes([buf[18], buf[19], buf[20], buf[21]]);
        let audio_data_offset = u64::from_le_bytes([
            buf[22], buf[23], buf[24], buf[25], buf[26], buf[27], buf[28], buf[29],
        ]);
        let cover_offset = u64::from_le_bytes([
            buf[30], buf[31], buf[32], buf[33], buf[34], buf[35], buf[36], buf[37],
        ]);
        let lyrics_offset = u64::from_le_bytes([
            buf[38], buf[39], buf[40], buf[41], buf[42], buf[43], buf[44], buf[45],
        ]);
        let metadata_offset = u64::from_le_bytes([
            buf[46], buf[47], buf[48], buf[49], buf[50], buf[51], buf[52], buf[53],
        ]);
        let extended_metadata_offset = u64::from_le_bytes([
            buf[54], buf[55], buf[56], buf[57], buf[58], buf[59], buf[60], buf[61],
        ]);
        let header_crc = u32::from_le_bytes([buf[62], buf[63], 0, 0]); // Nota: solo 2 bytes en este formato

        Ok(Self {
            compression_mode,
            sample_rate,
            channels,
            bit_depth,
            duration_ms,
            module_flags,
            frame_count,
            audio_data_offset,
            cover_offset,
            lyrics_offset,
            metadata_offset,
            extended_metadata_offset,
            header_crc,
        })
    }

    /// Escribir header a un writer
    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        let mut buf = [0u8; HEADER_SIZE];

        // Magic
        buf[0..4].copy_from_slice(MMPT_MAGIC);

        // Version
        buf[4] = MMPT_VERSION;

        // Compression Mode
        buf[5] = self.compression_mode;

        // Sample Rate
        buf[6..10].copy_from_slice(&self.sample_rate.to_le_bytes());

        // Channels
        buf[10] = self.channels;

        // Bit Depth
        buf[11] = self.bit_depth;

        // Duration
        buf[12..16].copy_from_slice(&self.duration_ms.to_le_bytes());

        // Module Flags
        buf[16..18].copy_from_slice(&self.module_flags.as_u16().to_le_bytes());

        // Frame Count
        buf[18..22].copy_from_slice(&self.frame_count.to_le_bytes());

        // Offsets
        buf[22..30].copy_from_slice(&self.audio_data_offset.to_le_bytes());
        buf[30..38].copy_from_slice(&self.cover_offset.to_le_bytes());
        buf[38..46].copy_from_slice(&self.lyrics_offset.to_le_bytes());
        buf[46..54].copy_from_slice(&self.metadata_offset.to_le_bytes());
        buf[54..62].copy_from_slice(&self.extended_metadata_offset.to_le_bytes());

        // CRC
        buf[62..64].copy_from_slice(&self.header_crc.to_le_bytes()[0..2]);

        writer.write_all(&buf)?;
        Ok(())
    }
}

impl Default for Mmpt2Header {
    fn default() -> Self {
        Self::new()
    }
}

/// Tipos de módulos que pueden ser incrustados
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleType {
    Cover = 0x01,
    Lyrics = 0x02,
    Metadata = 0x03,
    Extended = 0x04,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_flags() {
        let mut flags = ModuleFlags::new();
        assert!(!flags.has_cover());
        assert!(!flags.has_lyrics());

        flags.set_cover(true);
        assert!(flags.has_cover());
        assert!(!flags.has_lyrics());

        flags.set_lyrics(true);
        assert!(flags.has_cover());
        assert!(flags.has_lyrics());
    }

    #[test]
    fn test_header_creation() {
        let header = Mmpt2Header::new();
        assert_eq!(header.sample_rate, 44100);
        assert_eq!(header.channels, 2);
        assert_eq!(header.bit_depth, 16);
    }
}
