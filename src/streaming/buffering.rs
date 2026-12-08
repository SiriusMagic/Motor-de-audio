//! Adaptive buffering for network streaming

/// Adaptive buffer for streaming
pub struct AdaptiveBuffer {
    /// Minimum buffer size (frames)
    min_size: usize,
    /// Maximum buffer size (frames)
    max_size: usize,
    /// Current buffer size (frames)
    current_size: usize,
    /// Buffered frames
    frames: usize,
}

impl AdaptiveBuffer {
    /// Create new adaptive buffer
    pub fn new(min_size: usize, max_size: usize) -> Self {
        Self {
            min_size,
            max_size,
            current_size: min_size,
            frames: 0,
        }
    }

    /// Update buffer fill level
    pub fn update(&mut self, frames: usize) {
        self.frames = frames;
    }

    /// Should increase buffer size
    pub fn should_increase_buffer(&self) -> bool {
        self.frames < self.min_size && self.current_size < self.max_size
    }

    /// Should decrease buffer size
    pub fn should_decrease_buffer(&self) -> bool {
        self.frames > self.max_size && self.current_size > self.min_size
    }

    /// Adjust buffer size
    pub fn adjust(&mut self) {
        if self.should_increase_buffer() {
            self.current_size = (self.current_size * 2).min(self.max_size);
        } else if self.should_decrease_buffer() {
            self.current_size = (self.current_size / 2).max(self.min_size);
        }
    }

    /// Current target size
    pub fn target_size(&self) -> usize {
        self.current_size
    }

    /// Fill percentage
    pub fn fill_percent(&self) -> f32 {
        (self.frames as f32 / self.current_size as f32 * 100.0).min(100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adaptive_buffer() {
        let mut buf = AdaptiveBuffer::new(10, 100);
        buf.update(5);
        assert!(buf.should_increase_buffer());
        buf.adjust();
        assert_eq!(buf.target_size(), 20);
    }
}
