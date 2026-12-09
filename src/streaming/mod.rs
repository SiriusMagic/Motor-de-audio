//! Streaming audio + video decoder with synchronization

pub mod decoder_stream;
pub mod buffering;
pub mod realtime;
pub mod sync;

pub use decoder_stream::StreamingDecoder;
pub use buffering::AdaptiveBuffer;
pub use realtime::RealtimeStream;
pub use sync::{SyncClock, JitterBuffer};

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

/// Network statistics
#[derive(Debug, Clone, Default)]
pub struct NetworkStats {
    /// Bytes received
    pub bytes_received: u64,
    /// Bytes sent
    pub bytes_sent: u64,
    /// Average latency (ms)
    pub latency_ms: f32,
    /// Packet loss percentage
    pub packet_loss: f32,
    /// Bandwidth (Mbps)
    pub bandwidth_mbps: f32,
}
