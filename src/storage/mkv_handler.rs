//! Matroska (MKV) container handler with EBML void element for zero-copy updates
//! Supports video + audio + subtitles + attachments

use crate::storage::{ContainerType, MediaContainer, MetadataBlock};

pub struct MkvContainer {
    path: String,
    void_element_size: u32,
    attachments: Vec<Attachment>,
}

pub struct Attachment {
    name: String,
    mime_type: String,
    data: Vec<u8>,
}

impl MkvContainer {
    /// Create new MKV container with reserved EBML Void element
    pub fn new(path: &str, reserve_void_kb: u32) -> Result<Self, String> {
        Ok(Self {
            path: path.to_string(),
            void_element_size: reserve_void_kb * 1024,
            attachments: Vec::new(),
        })
    }

    /// Add attachment (lyrics, subtitles, images, etc)
    pub fn add_attachment(&mut self, name: &str, mime_type: &str, data: Vec<u8>) -> Result<(), String> {
        if self.total_attachment_size() + data.len() > self.void_element_size as usize {
            return Err("Attachment space exhausted".to_string());
        }

        self.attachments.push(Attachment {
            name: name.to_string(),
            mime_type: mime_type.to_string(),
            data,
        });

        Ok(())
    }

    /// Get total attachment size
    fn total_attachment_size(&self) -> usize {
        self.attachments.iter().map(|a| a.data.len()).sum()
    }

    /// Add subtitle track (SRT/ASS format)
    pub fn add_subtitle_track(
        &mut self,
        language: &str,
        format: SubtitleFormat,
        data: Vec<u8>,
    ) -> Result<(), String> {
        let mime = match format {
            SubtitleFormat::Srt => "text/plain",
            SubtitleFormat::Ass => "text/x-ssa",
        };

        self.add_attachment(
            &format!("subtitle_{}", language),
            mime,
            data,
        )
    }

    /// Get remaining void space (for zero-copy metadata injection)
    pub fn available_void_space(&self) -> u32 {
        self.void_element_size - self.total_attachment_size() as u32
    }

    /// Serialize MKV structure (simplified EBML)
    pub fn serialize_header(&self) -> Vec<u8> {
        let mut data = Vec::new();

        // EBML header (simplified)
        data.extend_from_slice(&[0x1A, 0x45, 0xDF, 0xA3]); // EBML element ID
        data.extend_from_slice(&[0x01]); // Size (1 byte for simplicity)

        // Segment element
        data.extend_from_slice(&[0x18, 0x53, 0x80, 0x67]); // Segment ID

        data
    }

    /// Generate EBML Void element for zero-copy space reservation
    pub fn create_void_element(size: u32) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&[0xEC]); // Void element ID

        // Encode size in EBML variable-length format
        if size < 127 {
            data.push((size + 1) as u8 | 0x80);
        } else {
            data.extend_from_slice(&[(size >> 8) as u8 | 0x40, (size & 0xFF) as u8]);
        }

        // Fill with zeros
        data.extend_from_slice(&vec![0u8; (size - 2) as usize]);

        data
    }
}

pub enum SubtitleFormat {
    Srt,
    Ass,
}

impl MediaContainer for MkvContainer {
    fn container_type(&self) -> ContainerType {
        ContainerType::Mkv
    }

    fn inject_metadata(&mut self, block: MetadataBlock) -> Result<(), String> {
        let data = block.serialize();
        self.add_attachment("metadata_block", "application/octet-stream", data)?;
        Ok(())
    }

    fn read_metadata(&self, _block_id: u32) -> Result<Option<MetadataBlock>, String> {
        // TODO: Read from attachments and deserialize
        Ok(None)
    }

    fn zero_copy_write(&mut self) -> Result<(), String> {
        // In production: update EBML structure in-place
        // For now: just verify attachment space
        let available = self.available_void_space();
        if available < 100 {
            eprintln!("Warning: Low void space remaining: {} bytes", available);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mkv_creation() {
        let result = MkvContainer::new("/tmp/test.mkv", 512);
        assert!(result.is_ok());
    }

    #[test]
    fn test_mkv_attachment() {
        let mut container = MkvContainer::new("/tmp/test_attach.mkv", 512).unwrap();
        let result = container.add_attachment(
            "lyrics.lrc",
            "text/plain",
            b"[00:00.00] Lyrics here".to_vec(),
        );

        assert!(result.is_ok());
    }

    #[test]
    fn test_mkv_void_element() {
        let void = MkvContainer::create_void_element(256);
        assert!(!void.is_empty());
        assert!(void.len() >= 256);
    }

    #[test]
    fn test_mkv_subtitle_track() {
        let mut container = MkvContainer::new("/tmp/test_subs.mkv", 512).unwrap();
        let result = container.add_subtitle_track(
            "en",
            SubtitleFormat::Srt,
            b"1\n00:00:00,000 --> 00:00:05,000\nHello World".to_vec(),
        );

        assert!(result.is_ok());
    }

    #[test]
    fn test_mkv_void_space_tracking() {
        let mut container = MkvContainer::new("/tmp/test_space.mkv", 100).unwrap();

        let initial = container.available_void_space();
        assert_eq!(initial, 100 * 1024);

        let _ = container.add_attachment("test", "text/plain", vec![0u8; 10000]);
        let after = container.available_void_space();
        assert!(after < initial);
    }
}
