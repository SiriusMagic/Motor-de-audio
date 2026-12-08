//! Audio frame structure

/// Single frame in MPT4.5 file
#[derive(Debug, Clone)]
pub struct Frame {
    /// Frame sync code
    pub sync_code: u16,
    /// Frame number
    pub frame_num: u32,
    /// Sample offset
    pub sample_offset: u32,
    /// Samples in frame
    pub sample_count: u16,
    /// Frame data (compressed)
    pub data: Vec<u8>,
}

impl Frame {
    /// Create new frame
    pub fn new(frame_num: u32, sample_offset: u32, sample_count: u16) -> Self {
        Self {
            sync_code: 0xFFF8,  // MPT4.5 frame sync
            frame_num,
            sample_offset,
            sample_count,
            data: Vec::new(),
        }
    }

    /// Get frame size in bytes
    pub fn size(&self) -> usize {
        self.data.len() + 10  // Header + data
    }

    /// Encode frame header
    pub fn header_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(10);
        bytes.extend_from_slice(&self.sync_code.to_le_bytes());
        bytes.extend_from_slice(&self.frame_num.to_le_bytes());
        bytes.extend_from_slice(&self.sample_offset.to_le_bytes());
        bytes.extend_from_slice(&self.sample_count.to_le_bytes());
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_creation() {
        let frame = Frame::new(0, 0, 4096);
        assert_eq!(frame.frame_num, 0);
        assert_eq!(frame.sample_count, 4096);
    }
}
