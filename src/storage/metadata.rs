//! Container-agnostic metadata block abstraction
//! Serializable to FLAC VORBIS_COMMENT or MKV attachments

use std::collections::HashMap;

pub struct MetadataBlock {
    pub id: u32,
    pub data: HashMap<String, String>,
    pub binary_attachments: Vec<(String, Vec<u8>)>,
}

impl MetadataBlock {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            data: HashMap::new(),
            binary_attachments: Vec::new(),
        }
    }

    /// Set string metadata
    pub fn set(&mut self, key: &str, value: &str) {
        self.data.insert(key.to_string(), value.to_string());
    }

    /// Get string metadata
    pub fn get(&self, key: &str) -> Option<&str> {
        self.data.get(key).map(|s| s.as_str())
    }

    /// Add binary attachment (image, etc)
    pub fn add_attachment(&mut self, name: &str, data: Vec<u8>) {
        self.binary_attachments.push((name.to_string(), data));
    }

    /// Serialize to Vorbis Comment format (FLAC-compatible)
    pub fn serialize(&self) -> Vec<u8> {
        let mut data = Vec::new();

        // Field count (4 bytes LE)
        let field_count = self.data.len() as u32;
        data.extend_from_slice(&field_count.to_le_bytes());

        // Each field: length (4 bytes) + "KEY=value"
        for (key, value) in &self.data {
            let field = format!("{}={}", key, value);
            let field_bytes = field.as_bytes();
            data.extend_from_slice(&(field_bytes.len() as u32).to_le_bytes());
            data.extend_from_slice(field_bytes);
        }

        data
    }

    /// Deserialize from Vorbis Comment format
    pub fn deserialize(data: &[u8]) -> Result<Self, String> {
        if data.len() < 4 {
            return Err("Data too short".to_string());
        }

        let field_count = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
        let mut pos = 4;
        let mut fields = HashMap::new();

        for _ in 0..field_count {
            if pos + 4 > data.len() {
                return Err("Truncated field length".to_string());
            }

            let field_len = u32::from_le_bytes([
                data[pos],
                data[pos + 1],
                data[pos + 2],
                data[pos + 3],
            ]) as usize;
            pos += 4;

            if pos + field_len > data.len() {
                return Err("Truncated field data".to_string());
            }

            let field_str = String::from_utf8(data[pos..pos + field_len].to_vec())
                .map_err(|e| e.to_string())?;

            if let Some(eq_pos) = field_str.find('=') {
                let key = field_str[..eq_pos].to_string();
                let value = field_str[eq_pos + 1..].to_string();
                fields.insert(key, value);
            }

            pos += field_len;
        }

        Ok(Self {
            id: 0,
            data: fields,
            binary_attachments: Vec::new(),
        })
    }

    /// Compute deduplication hash (MD5-like, simplified)
    pub fn compute_hash(&self) -> u64 {
        let mut hash = 0u64;

        for (key, value) in &self.data {
            hash = hash.wrapping_mul(31);
            for &byte in key.as_bytes() {
                hash = hash.wrapping_mul(31).wrapping_add(byte as u64);
            }
            hash = hash.wrapping_mul(31);
            for &byte in value.as_bytes() {
                hash = hash.wrapping_mul(31).wrapping_add(byte as u64);
            }
        }

        hash
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metadata_set_get() {
        let mut block = MetadataBlock::new(1);
        block.set("ARTIST", "Test Artist");
        block.set("TITLE", "Test Song");

        assert_eq!(block.get("ARTIST"), Some("Test Artist"));
        assert_eq!(block.get("TITLE"), Some("Test Song"));
    }

    #[test]
    fn test_metadata_serialize() {
        let mut block = MetadataBlock::new(1);
        block.set("ARTIST", "Test");

        let serialized = block.serialize();
        assert!(!serialized.is_empty());
    }

    #[test]
    fn test_metadata_roundtrip() {
        let mut block1 = MetadataBlock::new(1);
        block1.set("ARTIST", "Artist Name");
        block1.set("TITLE", "Song Title");
        block1.set("ALBUM", "Album Name");

        let serialized = block1.serialize();
        let block2 = MetadataBlock::deserialize(&serialized).unwrap();

        assert_eq!(block2.get("ARTIST"), Some("Artist Name"));
        assert_eq!(block2.get("TITLE"), Some("Song Title"));
        assert_eq!(block2.get("ALBUM"), Some("Album Name"));
    }

    #[test]
    fn test_metadata_hash() {
        let mut block1 = MetadataBlock::new(1);
        block1.set("ARTIST", "Same");

        let mut block2 = MetadataBlock::new(1);
        block2.set("ARTIST", "Same");

        // Same content should hash to same value
        assert_eq!(block1.compute_hash(), block2.compute_hash());
    }

    #[test]
    fn test_metadata_attachments() {
        let mut block = MetadataBlock::new(1);
        let image_data = vec![0xFF, 0xD8]; // JPEG header
        block.add_attachment("cover.jpg", image_data);

        assert_eq!(block.binary_attachments.len(), 1);
    }
}
