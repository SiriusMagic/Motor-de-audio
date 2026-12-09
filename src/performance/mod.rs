//! Performance optimizations: SIMD, threading, GPU acceleration

pub mod simd;
pub mod threading;
pub mod gpu;
pub mod gpu_accel;
pub mod simd_opt;
pub mod benchmarks;

pub use gpu::{GPUContext, GPUCapability, RealtimeOptimizer};
pub use gpu_accel::{GpuContext, GpuDct, GpuMotionEstimator, GpuBuffer};
pub use simd_opt::{SimdQuantizer, SimdMotionEstimator, SimdPredictor, SimdDct};
pub use benchmarks::{CodecBenchmark, BenchmarkResult};

/// Performance profiling metrics
#[derive(Debug, Clone, Default)]
pub struct PerfMetrics {
    /// Encode time (milliseconds)
    pub encode_time_ms: f32,
    /// Decode time (milliseconds)
    pub decode_time_ms: f32,
    /// Memory used (megabytes)
    pub memory_used_mb: f32,
    /// CPU usage percentage
    pub cpu_percent: f32,
    /// Compression ratio achieved
    pub compression_ratio: f32,
    /// Throughput (MB/s)
    pub throughput_mbs: f32,
}

impl PerfMetrics {
    /// Create new metrics
    pub fn new() -> Self {
        Self::default()
    }

    /// Pretty print metrics
    pub fn print(&self) {
        println!("Performance Metrics:");
        println!("  Encode time: {:.2} ms", self.encode_time_ms);
        println!("  Decode time: {:.2} ms", self.decode_time_ms);
        println!("  Memory used: {:.2} MB", self.memory_used_mb);
        println!("  CPU usage: {:.1}%", self.cpu_percent);
        println!("  Compression: {:.2}x", self.compression_ratio);
        println!("  Throughput: {:.2} MB/s", self.throughput_mbs);
    }
}
