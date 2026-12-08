//! Performance optimizations: SIMD, threading, GPU acceleration

pub mod simd;
pub mod threading;

/// Performance profiling
#[derive(Debug, Clone, Default)]
pub struct PerfMetrics {
    pub encode_time_ms: f32,
    pub decode_time_ms: f32,
    pub memory_used_mb: f32,
    pub cpu_percent: f32,
}

impl PerfMetrics {
    /// Create new metrics
    pub fn new() -> Self {
        Self::default()
    }
}
