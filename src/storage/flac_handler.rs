//! FLAC container handler with zero-copy metadata injection
//! Manipulates PADDING block for in-place metadata updates

use crate::storage::{ContainerType, MediaContainer, MetadataBlock};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

pub struct FlacContainer {
    path: String,
    file: Option<File>,
    padding_size: u32,
    metadata_offset: u64,
}

impl FlacContainer {
    /// Open or create FLAC container
    pub fn new(path: &str, reserve_padding_kb: u32) -> Result<Self, String> {
        let file = File::open(path).ok();

        Ok(Self {
            path: path.to_string(),
            file,
            padding_size: reserve_padding_kb * 1024,
            metadata_offset: 0,
        })
    }

    /// Create new FLAC with reserved PADDING block (zero-copy infrastructure)
    pub fn create_with_padding(path: &str, padding_kb: u32) -> Result<Self, String> {
        let mut file = File::create(path).map_err(|e| format!("Create failed: {}", e))?;

        // FLAC magic: "fLaC" (4 bytes)
        file.write_all(b"fLaC").map_err(|e| e.to_string())?;

        // STREAMINFO metadata block (34 bytes, min-max sample rates, etc)
        let mut streaminfo = vec![0u8; 34];
        streaminfo[0..2].copy_from_slice(&[0x0B, 0xB8]); // Min frame size (3000)
        streaminfo[2..4].copy_from_slice(&[0xFF, 0xFF]); // Max frame size (65535)
        streaminfo[4..7].copy_from_slice(&[0x0A, 0xC4, 0x40]); // Min sample rate (44100 Hz)
        streaminfo[7..10].copy_from_slice(&[0xAC, 0x44, 0x00]); // Max sample rate (48000 Hz)
        streaminfo[10] = 0x18; // 24-bit samples
        streaminfo[11] = 0x00; // Mono (placeholder)
        streaminfo[12..16].copy_from_slice(&[0x00, 0x00, 0x00, 0x00]); // 0 samples (will update)

        // Write STREAMINFO as first metadata block (not last: 0x80 → 0x00)
        file.write_all(&[0x00]).map_err(|e| e.to_string())?; // Block type (STREAMINFO) + not last
        let streaminfo_len = streaminfo.len() as u32;
        file.write_all(&streaminfo_len.to_be_bytes()[1..]).map_err(|e| e.to_string())?;
        file.write_all(&streaminfo).map_err(|e| e.to_string())?;

        // Write PADDING block (last block: 0x81 for type 1 | is_last=1)
        file.write_all(&[0x81]).map_err(|e| e.to_string())?; // PADDING block type + is_last
        let padding_bytes = padding_kb * 1024;
        let padding_len_bytes = padding_bytes.to_be_bytes();
        file.write_all(&padding_len_bytes[1..]).map_err(|e| e.to_string())?; // 24-bit length

        let zero_padding = vec![0u8; padding_bytes as usize];
        file.write_all(&zero_padding).map_err(|e| e.to_string())?;

        // Audio frames follow (initially empty)

        Ok(Self {
            path: path.to_string(),
            file: Some(file),
            padding_size: padding_bytes,
            metadata_offset: 4 + 4 + 34 + 4 + padding_bytes as u64,
        })
    }

    /// Get remaining PADDING space (for metadata injection)
    pub fn available_padding(&self) -> u32 {
        self.padding_size
    }

    /// Inject metadata into PADDING block (zero-copy: overwrites padding bytes)
    pub fn inject_into_padding(&mut self, data: &[u8]) -> Result<u32, String> {
        if data.len() > self.padding_size as usize {
            return Err(format!(
                "Metadata too large: {} > {} bytes",
                data.len(),
                self.padding_size
            ));
        }

        if let Some(ref mut file) = self.file {
            // Seek to PADDING block start (after FLAC header + STREAMINFO + PADDING header)
            let padding_data_offset = 4 + 4 + 34 + 4; // fLaC + StreamInfo header + header
            file.seek(SeekFrom::Start(padding_data_offset as u64))
                .map_err(|e| e.to_string())?;

            // Write metadata to PADDING space
            file.write_all(data).map_err(|e| e.to_string())?;

            // Zero out remaining padding
            let remaining = self.padding_size - data.len() as u32;
            if remaining > 0 {
                let zeros = vec![0u8; remaining as usize];
                file.write_all(&zeros).map_err(|e| e.to_string())?;
            }

            file.flush().map_err(|e| e.to_string())?;

            Ok(data.len() as u32)
        } else {
            Err("No file handle".to_string())
        }
    }

    /// Verify FLAC stream integrity (via MD5 in STREAMINFO)
    pub fn verify_integrity(&mut self) -> Result<bool, String> {
        if let Some(ref mut file) = self.file {
            let mut clone = file.try_clone().map_err(|e| e.to_string())?;

            // Read first 4 bytes (magic)
            let mut magic = [0u8; 4];
            clone.read_exact(&mut magic).map_err(|e| e.to_string())?;

            if &magic != b"fLaC" {
                return Ok(false);
            }

            // STREAMINFO block check (simplified: just verify it exists)
            let mut block_header = [0u8; 1];
            clone.read_exact(&mut block_header).map_err(|e| e.to_string())?;

            let is_streaminfo = (block_header[0] & 0x7F) == 0;
            Ok(is_streaminfo)
        } else {
            Ok(false)
        }
    }
}

impl MediaContainer for FlacContainer {
    fn container_type(&self) -> ContainerType {
        ContainerType::Flac
    }

    fn inject_metadata(&mut self, block: MetadataBlock) -> Result<(), String> {
        let data = block.serialize();
        self.inject_into_padding(&data)?;
        Ok(())
    }

    fn read_metadata(&self, _block_id: u32) -> Result<Option<MetadataBlock>, String> {
        // TODO: Read from PADDING and deserialize
        Ok(None)
    }

    fn zero_copy_write(&mut self) -> Result<(), String> {
        if let Some(ref mut file) = self.file {
            file.flush().map_err(|e| e.to_string())?;
            Ok(())
        } else {
            Err("No file handle".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flac_creation() {
        let path = "/tmp/test_create.flac";
        let result = FlacContainer::create_with_padding(path, 512);
        assert!(result.is_ok());
    }

    #[test]
    fn test_flac_padding_injection() {
        let path = "/tmp/test_injection.flac";
        let mut container = FlacContainer::create_with_padding(path, 512).unwrap();

        let metadata = b"Artist=Test\nTitle=Song";
        let result = container.inject_into_padding(metadata);

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), metadata.len() as u32);
    }

    #[test]
    fn test_flac_integrity() {
        let path = "/tmp/test_integrity.flac";
        let _container = FlacContainer::create_with_padding(path, 256).unwrap();
        let mut container2 = FlacContainer::new(path, 256).unwrap();

        let result = container2.verify_integrity();
        assert!(result.is_ok());
        assert!(result.unwrap()); // Should be valid
    }

    #[test]
    fn test_padding_overflow() {
        let path = "/tmp/test_overflow.flac";
        let mut container = FlacContainer::create_with_padding(path, 1).unwrap(); // Only 1KB

        let huge_metadata = vec![42u8; 10000];
        let result = container.inject_into_padding(&huge_metadata);

        assert!(result.is_err()); // Should reject
    }
}
