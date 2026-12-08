//! Metadata handling (ID3-like)

use std::collections::HashMap;

/// Metadata tags for audio files
#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub tags: HashMap<String, String>,
    pub cover_art: Option<Vec<u8>>,
}

impl Metadata {
    /// Create new metadata
    pub fn new() -> Self {
        Self::default()
    }

    /// Set tag
    pub fn set_tag(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.tags.insert(key.into(), value.into());
    }

    /// Get tag
    pub fn get_tag(&self, key: &str) -> Option<&String> {
        self.tags.get(key)
    }

    /// Set cover art (JPEG/PNG)
    pub fn set_cover_art(&mut self, data: Vec<u8>) {
        self.cover_art = Some(data);
    }

    /// Get cover art size in bytes
    pub fn cover_art_size(&self) -> usize {
        self.cover_art.as_ref().map(|art| art.len()).unwrap_or(0)
    }

    /// Serialize metadata to bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();

        // Number of tags (u16)
        bytes.extend_from_slice(&(self.tags.len() as u16).to_le_bytes());

        // Tags
        for (k, v) in &self.tags {
            bytes.extend_from_slice(&(k.len() as u16).to_le_bytes());
            bytes.extend_from_slice(k.as_bytes());
            bytes.extend_from_slice(&(v.len() as u16).to_le_bytes());
            bytes.extend_from_slice(v.as_bytes());
        }

        // Cover art flag and data
        if let Some(art) = &self.cover_art {
            bytes.push(1);
            bytes.extend_from_slice(&(art.len() as u32).to_le_bytes());
            bytes.extend_from_slice(art);
        } else {
            bytes.push(0);
        }

        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metadata_tags() {
        let mut meta = Metadata::new();
        meta.set_tag("title", "Test Song");
        meta.set_tag("artist", "Test Artist");

        assert_eq!(meta.get_tag("title"), Some(&"Test Song".to_string()));
        assert_eq!(meta.get_tag("artist"), Some(&"Test Artist".to_string()));
    }
}
