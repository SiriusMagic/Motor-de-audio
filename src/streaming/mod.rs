//! Streaming audio decoder and buffer management

pub mod decoder_stream;
pub mod buffering;

pub use decoder_stream::StreamingDecoder;
pub use buffering::AdaptiveBuffer;

/// Streaming state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    /// Waiting for data
    Buffering,
    /// Playing
    Playing,
    /// Paused
    Paused,
    /// Finished
    Finished,
    /// Error
    Error,
}
