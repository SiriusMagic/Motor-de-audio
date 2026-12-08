#![warn(missing_docs)]

//! # Motor de Audio - Codec MPT4.5
//!
//! High-performance audio codec for streaming on Android
//! with zero garbage collection overhead.

pub mod codec;
pub mod format;
pub mod audio;
pub mod streaming;
pub mod performance;
pub mod utils;
pub mod error;
pub mod converter;
pub mod mpt4;

#[cfg(feature = "android")]
pub mod android;

pub use codec::{Encoder, Decoder};
pub use format::MptFile;
pub use audio::AudioBuffer;
pub use error::{AudioError, AudioResult, ErrorHandler, RecoveryStrategy};

/// Audio sample type (32-bit floating point)
pub type Sample = f32;

/// Sample rate in Hz
pub type SampleRate = u32;

/// MPT4.5 Quality Category
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quality {
    /// Maximum quality: 320kbps+ with full metadata
    Cinema,
    /// Balanced: 128-192kbps with minimal metadata
    Balanced,
    /// Battery optimized: 32-64kbps, audio only
    EcoBattery,
}

/// Configuration for codec operations
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// Quality level
    pub quality: Quality,
    /// Target sample rate
    pub sample_rate: SampleRate,
    /// Number of channels
    pub channels: u8,
    /// Buffer size for processing
    pub buffer_size: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            quality: Quality::Balanced,
            sample_rate: 44100,
            channels: 2,
            buffer_size: 4096,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_default() {
        let cfg = Config::default();
        assert_eq!(cfg.quality, Quality::Balanced);
        assert_eq!(cfg.sample_rate, 44100);
        assert_eq!(cfg.channels, 2);
    }
}
