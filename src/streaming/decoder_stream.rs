//! Streaming decoder for progressive playback

use crate::codec::Decoder;
use crate::Sample;

/// Streaming decoder that processes frames progressively
pub struct StreamingDecoder {
    decoder: Decoder,
    frame_buffer: Vec<Sample>,
    frame_index: usize,
}

impl StreamingDecoder {
    /// Create new streaming decoder
    pub fn new(decoder: Decoder) -> Self {
        Self {
            decoder,
            frame_buffer: Vec::new(),
            frame_index: 0,
        }
    }

    /// Push compressed frame data
    pub fn push_frame(&mut self, frame_data: &[u8]) {
        let decoded = self.decoder.decode(frame_data);
        self.frame_buffer.extend_from_slice(&decoded);
    }

    /// Get decoded samples
    pub fn read(&mut self, len: usize) -> Vec<Sample> {
        let end = (self.frame_index + len).min(self.frame_buffer.len());
        let samples = self.frame_buffer[self.frame_index..end].to_vec();
        self.frame_index = end;
        samples
    }

    /// Current position
    pub fn position(&self) -> usize {
        self.frame_index
    }

    /// Buffered samples
    pub fn buffered(&self) -> usize {
        self.frame_buffer.len() - self.frame_index
    }
}
