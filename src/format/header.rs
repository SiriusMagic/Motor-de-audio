//! MPT4.5 file header

use crate::Quality;

/// MPT4.5 file header
#[derive(Debug, Clone)]
pub struct FileHeader {
    /// Magic number: "MPT4"
    pub magic: [u8; 4],
    /// Version: 5
    pub version: u8,
    /// Quality category
    pub quality: Quality,
    /// Sample rate
    pub sample_rate: u32,
    /// Number of channels
    pub channels: u8,
    /// Total samples in file
    pub total_samples: u32,
    /// Frame size
    pub frame_size: u16,
}

impl FileHeader {
    /// Create new file header
    pub fn new(quality: Quality, sample_rate: u32, channels: u8) -> Self {
        Self {
            magic: *b"MPT4",
            version: 5,
            quality,
            sample_rate,
            channels,
            total_samples: 0,
            frame_size: 4096,
        }
    }

    /// Encode header to bytes
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(16);
        bytes.extend_from_slice(&self.magic);
        bytes.push(self.version);
        bytes.push(self.quality as u8);
        bytes.extend_from_slice(&self.sample_rate.to_le_bytes());
        bytes.push(self.channels);
        bytes.extend_from_slice(&self.total_samples.to_le_bytes());
        bytes.extend_from_slice(&self.frame_size.to_le_bytes());
        bytes
    }

    /// Decode header from bytes
    pub fn from_bytes(data: &[u8]) -> Option<Self> {
        if data.len() < 16 {
            return None;
        }

        let magic = [data[0], data[1], data[2], data[3]];
        if magic != *b"MPT4" {
            return None;
        }

        let version = data[4];
        if version != 5 {
            return None;
        }

        let quality = match data[5] {
            0 => Quality::Cinema,
            1 => Quality::Balanced,
            2 => Quality::EcoBattery,
            _ => return None,
        };

        let sample_rate = u32::from_le_bytes([data[6], data[7], data[8], data[9]]);
        let channels = data[10];
        let total_samples = u32::from_le_bytes([data[11], data[12], data[13], data[14]]);
        let frame_size = u16::from_le_bytes([data[15], data[16]]);

        Some(Self {
            magic,
            version,
            quality,
            sample_rate,
            channels,
            total_samples,
            frame_size,
        })
    }
}

impl Quality {
    fn as_u8(self) -> u8 {
        match self {
            Quality::Cinema => 0,
            Quality::Balanced => 1,
            Quality::EcoBattery => 2,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_header_roundtrip() {
        let header = FileHeader::new(Quality::Balanced, 44100, 2);
        let bytes = header.to_bytes();
        let decoded = FileHeader::from_bytes(&bytes).unwrap();

        assert_eq!(decoded.magic, *b"MPT4");
        assert_eq!(decoded.version, 5);
        assert_eq!(decoded.quality, Quality::Balanced);
        assert_eq!(decoded.sample_rate, 44100);
        assert_eq!(decoded.channels, 2);
    }
}
