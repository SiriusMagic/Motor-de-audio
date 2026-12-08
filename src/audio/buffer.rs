//! Ring buffer for audio streaming (lockfree design)

use crate::Sample;

/// Lockfree circular buffer for audio streaming
pub struct AudioBuffer {
    data: Vec<Sample>,
    write_pos: usize,
    read_pos: usize,
    capacity: usize,
    channels: u8,
}

impl AudioBuffer {
    /// Create new audio buffer
    pub fn new(channels: u8, size: usize) -> Self {
        Self {
            data: vec![0.0; size],
            write_pos: 0,
            read_pos: 0,
            capacity: size,
            channels,
        }
    }

    /// Write samples to buffer
    pub fn write(&mut self, samples: &[Sample]) {
        for &sample in samples {
            self.data[self.write_pos] = sample;
            self.write_pos = (self.write_pos + 1) % self.capacity;
        }
    }

    /// Read samples from buffer
    pub fn read(&mut self, len: usize) -> Vec<Sample> {
        let mut output = Vec::with_capacity(len);
        for _ in 0..len {
            if self.read_pos < self.capacity {
                output.push(self.data[self.read_pos]);
                self.read_pos = (self.read_pos + 1) % self.capacity;
            }
        }
        output
    }

    /// Get buffer fill level (0.0 to 1.0)
    pub fn fill_level(&self) -> f32 {
        let used = if self.write_pos >= self.read_pos {
            self.write_pos - self.read_pos
        } else {
            self.capacity - self.read_pos + self.write_pos
        };
        used as f32 / self.capacity as f32
    }

    /// Is buffer empty
    pub fn is_empty(&self) -> bool {
        self.write_pos == self.read_pos
    }

    /// Is buffer full
    pub fn is_full(&self) -> bool {
        (self.write_pos + 1) % self.capacity == self.read_pos
    }

    /// Clear buffer
    pub fn clear(&mut self) {
        self.write_pos = 0;
        self.read_pos = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_buffer_creation() {
        let buf = AudioBuffer::new(2, 1024);
        assert!(buf.is_empty());
    }

    #[test]
    fn test_buffer_roundtrip() {
        let mut buf = AudioBuffer::new(1, 100);
        let samples = vec![0.5, 0.3, 0.2];
        buf.write(&samples);
        let read = buf.read(3);
        assert_eq!(read, samples);
    }
}
