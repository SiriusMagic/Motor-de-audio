//! Audio processing and playback

pub mod buffer;
pub mod resampler;
pub mod dsp;
pub mod loudness;
pub mod eq;

pub use buffer::AudioBuffer;
pub use resampler::Resampler;
pub use loudness::LoudnessNormalizer;
pub use eq::{EqPreset, ThreeBandEq};

use crate::Sample;

/// Audio playback engine
pub struct PlaybackEngine {
    buffer: AudioBuffer,
    resampler: Option<Resampler>,
}

impl PlaybackEngine {
    /// Create new playback engine
    pub fn new(channels: u8, buffer_size: usize) -> Self {
        Self {
            buffer: AudioBuffer::new(channels, buffer_size),
            resampler: None,
        }
    }

    /// Write samples to buffer
    pub fn write(&mut self, samples: &[Sample]) {
        self.buffer.write(samples);
    }

    /// Read samples from buffer
    pub fn read(&mut self, len: usize) -> Vec<Sample> {
        self.buffer.read(len)
    }

    /// Current buffer fill level
    pub fn fill_level(&self) -> f32 {
        self.buffer.fill_level()
    }
}
