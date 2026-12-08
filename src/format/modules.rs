//! Módulos incrustables en archivos MMPT2

use crate::errors::{Error, Result};
use std::collections::HashMap;
use std::io::{Read, Write};

/// Módulo de Portada (Cover Image)
#[derive(Debug, Clone)]
pub struct CoverModule {
    pub format: ImageFormat,
    pub width: u16,
    pub height: u16,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg = 0x00,
    Png = 0x01,
    Webp = 0x02,
}

impl CoverModule {
    pub fn new(format: ImageFormat, width: u16, height: u16, data: Vec<u8>) -> Self {
        Self {
            format,
            width,
            height,
            data,
        }
    }

    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        // Module Header (8 bytes)
        writer.write_all(&[0x01])?; // Type ID: Cover
        writer.write_all(&[self.format as u8])?; // Format
        writer.write_all(&self.width.to_le_bytes())?;
        writer.write_all(&self.height.to_le_bytes())?;
        writer.write_all(&(self.data.len() as u32).to_le_bytes())?;
        // Image Data
        writer.write_all(&self.data)?;
        Ok(())
    }

    pub fn read_from<R: Read>(reader: &mut R) -> Result<Self> {
        let mut header = [0u8; 8];
        reader.read_exact(&mut header)?;

        let type_id = header[0];
        if type_id != 0x01 {
            return Err(Error::InvalidModuleFormat);
        }

        let format = match header[1] {
            0x00 => ImageFormat::Jpeg,
            0x01 => ImageFormat::Png,
            0x02 => ImageFormat::Webp,
            _ => return Err(Error::InvalidModuleFormat),
        };

        let width = u16::from_le_bytes([header[2], header[3]]);
        let height = u16::from_le_bytes([header[4], header[5]]);
        let data_size = u32::from_le_bytes([header[6], header[7], 0, 0]) as usize; // Ajuste: solo 2 bytes

        let mut data = vec![0u8; data_size];
        reader.read_exact(&mut data)?;

        Ok(Self {
            format,
            width,
            height,
            data,
        })
    }
}

/// Módulo de Letras (Lyrics)
#[derive(Debug, Clone)]
pub struct LyricsModule {
    pub encoding: Encoding,
    pub sync_format: SyncFormat,
    pub lines: Vec<LyricLine>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Utf8 = 0x00,
    Utf16 = 0x01,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncFormat {
    Lrc = 0x00,
    Srt = 0x01,
}

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub timestamp_ms: u32,
    pub text: String,
}

impl LyricsModule {
    pub fn new(encoding: Encoding, sync_format: SyncFormat) -> Self {
        Self {
            encoding,
            sync_format,
            lines: Vec::new(),
        }
    }

    pub fn add_line(&mut self, timestamp_ms: u32, text: String) {
        self.lines.push(LyricLine {
            timestamp_ms,
            text,
        });
    }

    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        // Module Header (8 bytes)
        writer.write_all(&[0x02])?; // Type ID: Lyrics
        writer.write_all(&[self.encoding as u8])?;
        writer.write_all(&[self.sync_format as u8])?;
        writer.write_all(&[0])?; // Reserved
        writer.write_all(&(self.lines.len() as u16).to_le_bytes())?;

        // Calculate data size
        let data_size: u32 = self
            .lines
            .iter()
            .map(|l| {
                let mm = l.timestamp_ms / 60000;
                let ss = (l.timestamp_ms % 60000) / 1000;
                let cc = ((l.timestamp_ms % 1000) / 10) as u32;
                // LRC format: [mm:ss.cc] text\n
                format!("[{:02}:{:02}.{:02}] {}\n", mm, ss, cc, l.text).len() as u32
            })
            .sum();

        writer.write_all(&data_size.to_le_bytes())?;

        // Write lyrics
        for line in &self.lines {
            let mm = line.timestamp_ms / 60000;
            let ss = (line.timestamp_ms % 60000) / 1000;
            let cc = ((line.timestamp_ms % 1000) / 10) as u32;
            let lrc_line = format!("[{:02}:{:02}.{:02}] {}\n", mm, ss, cc, line.text);
            writer.write_all(lrc_line.as_bytes())?;
        }

        Ok(())
    }

    pub fn read_from<R: Read>(reader: &mut R) -> Result<Self> {
        let mut header = [0u8; 8];
        reader.read_exact(&mut header)?;

        let type_id = header[0];
        if type_id != 0x02 {
            return Err(Error::InvalidModuleFormat);
        }

        let encoding = match header[1] {
            0x00 => Encoding::Utf8,
            0x01 => Encoding::Utf16,
            _ => return Err(Error::InvalidModuleFormat),
        };

        let sync_format = match header[2] {
            0x00 => SyncFormat::Lrc,
            0x01 => SyncFormat::Srt,
            _ => return Err(Error::InvalidModuleFormat),
        };

        let _line_count = u16::from_le_bytes([header[4], header[5]]) as usize;
        let _data_size = u32::from_le_bytes([header[6], header[7], 0, 0]) as usize;

        // Simple parsing: read all remaining data
        let mut all_data = Vec::new();
        reader.read_to_end(&mut all_data)?;
        let data_str = String::from_utf8(all_data).map_err(|_| Error::InvalidData("Invalid UTF-8 in lyrics".to_string()))?;

        let mut lines = Vec::new();
        for line in data_str.lines() {
            if line.starts_with('[') && line.contains(']') {
                // Parse LRC format: [mm:ss.cc] text
                if let Some(end_bracket) = line.find(']') {
                    let time_part = &line[1..end_bracket];
                    let text_part = &line[end_bracket + 1..].trim();

                    if let Ok(timestamp_ms) = parse_lrc_timestamp(time_part) {
                        lines.push(LyricLine {
                            timestamp_ms,
                            text: text_part.to_string(),
                        });
                    }
                }
            }
        }

        Ok(Self {
            encoding,
            sync_format,
            lines,
        })
    }
}

fn parse_lrc_timestamp(s: &str) -> Result<u32> {
    // Format: mm:ss.cc
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 2 {
        return Err(Error::InvalidData("Invalid LRC timestamp format".to_string()));
    }

    let mm: u32 = parts[0].parse().map_err(|_| Error::InvalidData("Invalid minute".to_string()))?;
    let sec_parts: Vec<&str> = parts[1].split('.').collect();
    if sec_parts.len() != 2 {
        return Err(Error::InvalidData("Invalid LRC timestamp format".to_string()));
    }

    let ss: u32 = sec_parts[0].parse().map_err(|_| Error::InvalidData("Invalid second".to_string()))?;
    let cc: u32 = sec_parts[1].parse().map_err(|_| Error::InvalidData("Invalid centisecond".to_string()))?;

    Ok(mm * 60000 + ss * 1000 + cc * 10)
}

/// Módulo de Metadata Básico
#[derive(Debug, Clone)]
pub struct MetadataModule {
    pub fields: HashMap<String, String>,
}

impl MetadataModule {
    pub fn new() -> Self {
        Self {
            fields: HashMap::new(),
        }
    }

    pub fn set(&mut self, key: String, value: String) {
        self.fields.insert(key, value);
    }

    pub fn get(&self, key: &str) -> Option<&String> {
        self.fields.get(key)
    }

    pub fn write_to<W: Write>(&self, writer: &mut W) -> Result<()> {
        // Module Header
        writer.write_all(&[0x03])?; // Type ID: Metadata
        writer.write_all(&[0])?; // Reserved
        writer.write_all(&(self.fields.len() as u16).to_le_bytes())?;

        // Calculate data size
        let data_size: u32 = self
            .fields
            .iter()
            .map(|(k, v)| 1 + k.len() + 2 + v.len())
            .sum::<usize>() as u32;
        writer.write_all(&data_size.to_le_bytes())?;

        // Write fields
        for (key, value) in &self.fields {
            writer.write_all(&[key.len() as u8])?;
            writer.write_all(key.as_bytes())?;
            writer.write_all(&(value.len() as u16).to_le_bytes())?;
            writer.write_all(value.as_bytes())?;
        }

        Ok(())
    }

    pub fn read_from<R: Read>(reader: &mut R) -> Result<Self> {
        let mut header = [0u8; 8];
        reader.read_exact(&mut header)?;

        let type_id = header[0];
        if type_id != 0x03 {
            return Err(Error::InvalidModuleFormat);
        }

        let field_count = u16::from_le_bytes([header[2], header[3]]) as usize;
        let _data_size = u32::from_le_bytes([header[4], header[7], 0, 0]) as usize;

        let mut fields = HashMap::new();
        for _ in 0..field_count {
            let mut key_len = [0u8; 1];
            reader.read_exact(&mut key_len)?;
            let mut key_buf = vec![0u8; key_len[0] as usize];
            reader.read_exact(&mut key_buf)?;
            let key = String::from_utf8(key_buf).map_err(|_| Error::InvalidData("Invalid UTF-8 in key".to_string()))?;

            let mut val_len_buf = [0u8; 2];
            reader.read_exact(&mut val_len_buf)?;
            let val_len = u16::from_le_bytes(val_len_buf) as usize;
            let mut val_buf = vec![0u8; val_len];
            reader.read_exact(&mut val_buf)?;
            let value = String::from_utf8(val_buf).map_err(|_| Error::InvalidData("Invalid UTF-8 in value".to_string()))?;

            fields.insert(key, value);
        }

        Ok(Self { fields })
    }
}

impl Default for MetadataModule {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cover_module() {
        let cover = CoverModule::new(ImageFormat::Jpeg, 1920, 1080, vec![0xFF; 100]);
        assert_eq!(cover.width, 1920);
        assert_eq!(cover.height, 1080);
    }

    #[test]
    fn test_lyrics_module() {
        let mut lyrics = LyricsModule::new(Encoding::Utf8, SyncFormat::Lrc);
        lyrics.add_line(0, "First line".to_string());
        lyrics.add_line(5000, "Second line".to_string());
        assert_eq!(lyrics.lines.len(), 2);
    }

    #[test]
    fn test_metadata_module() {
        let mut metadata = MetadataModule::new();
        metadata.set("ARTIST".to_string(), "John Doe".to_string());
        metadata.set("TITLE".to_string(), "My Song".to_string());
        assert_eq!(metadata.get("ARTIST"), Some(&"John Doe".to_string()));
    }

    #[test]
    fn test_lrc_timestamp_parsing() {
        assert_eq!(parse_lrc_timestamp("01:30.50").unwrap(), 90500);
        assert_eq!(parse_lrc_timestamp("00:05.00").unwrap(), 5000);
    }
}
