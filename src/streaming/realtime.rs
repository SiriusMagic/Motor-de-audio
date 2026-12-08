//! Real-time streaming with adaptive bitrate and quality switching

use crate::Sample;
use super::{StreamState, NetworkStats};

/// Real-time streaming controller
pub struct RealtimeStream {
    state: StreamState,
    buffer_target: f32,
    quality_level: u8,
    network_stats: NetworkStats,
    frame_count: u64,
    skipped_frames: u64,
}

impl RealtimeStream {
    /// Create new real-time stream
    pub fn new() -> Self {
        Self {
            state: StreamState::Buffering,
            buffer_target: 0.5,
            quality_level: 1,  // Balanced
            network_stats: NetworkStats::default(),
            frame_count: 0,
            skipped_frames: 0,
        }
    }

    /// Update network statistics
    pub fn update_network_stats(&mut self, stats: NetworkStats) {
        self.network_stats = stats;

        // Adaptive quality based on network
        self.quality_level = match (self.network_stats.bandwidth_mbps,
                                     self.network_stats.latency_ms) {
            // High bandwidth, low latency -> Cinema
            (bw, lat) if bw > 1.0 && lat < 50.0 => 0,
            // Medium bandwidth -> Balanced
            (bw, _) if bw > 0.5 => 1,
            // Low bandwidth -> EcoBattery
            _ => 2,
        };
    }

    /// Update buffer fill level
    pub fn update_buffer_fill(&mut self, current_fill: f32) {
        // Transition between states based on buffer
        self.state = match current_fill {
            f if f < 0.1 => StreamState::Buffering,
            f if f > 0.9 => StreamState::Error,
            _ => {
                if self.state == StreamState::Buffering && current_fill > self.buffer_target {
                    StreamState::Playing
                } else {
                    self.state
                }
            }
        };
    }

    /// Process frame with real-time constraints
    pub fn process_frame(&mut self, frame_time_ms: f32, deadline_ms: f32) -> bool {
        self.frame_count += 1;

        // Check if frame exceeded deadline
        if frame_time_ms > deadline_ms {
            self.skipped_frames += 1;
            return false;  // Skip this frame
        }

        true  // Frame processed successfully
    }

    /// Get current quality level (0=Cinema, 1=Balanced, 2=EcoBattery)
    pub fn get_quality_level(&self) -> u8 {
        self.quality_level
    }

    /// Get stream state
    pub fn get_state(&self) -> StreamState {
        self.state
    }

    /// Get frame skip ratio
    pub fn get_skip_ratio(&self) -> f32 {
        if self.frame_count == 0 {
            0.0
        } else {
            self.skipped_frames as f32 / self.frame_count as f32
        }
    }

    /// Get recommended buffer target
    pub fn get_buffer_target(&self) -> f32 {
        match self.network_stats.packet_loss {
            pl if pl > 5.0 => 0.7,   // High loss -> larger buffer
            pl if pl > 2.0 => 0.6,   // Medium loss
            _ => 0.4,                 // Low loss -> smaller buffer
        }
    }

    /// Set pause
    pub fn pause(&mut self) {
        self.state = StreamState::Paused;
    }

    /// Resume playback
    pub fn resume(&mut self) {
        if self.state == StreamState::Paused {
            self.state = StreamState::Playing;
        }
    }
}

impl Default for RealtimeStream {
    fn default() -> Self {
        Self::new()
    }
}

/// Low-latency audio buffer with priority queue
pub struct LowLatencyBuffer {
    buffer: Vec<Sample>,
    write_pos: usize,
    read_pos: usize,
    capacity: usize,
    priority_frames: Vec<(u32, usize)>,  // (priority, position)
}

impl LowLatencyBuffer {
    /// Create new low-latency buffer
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: vec![0.0; capacity],
            write_pos: 0,
            read_pos: 0,
            capacity,
            priority_frames: Vec::new(),
        }
    }

    /// Add frame with priority (0=lowest, 100=highest)
    pub fn add_frame(&mut self, samples: &[Sample], priority: u32) {
        let frame_pos = self.write_pos;

        for &sample in samples {
            self.buffer[self.write_pos] = sample;
            self.write_pos = (self.write_pos + 1) % self.capacity;
        }

        self.priority_frames.push((priority, frame_pos));
        self.priority_frames.sort_by(|a, b| b.0.cmp(&a.0));  // High priority first
    }

    /// Get next priority frame
    pub fn get_priority_frame(&mut self) -> Option<Vec<Sample>> {
        if let Some((_, pos)) = self.priority_frames.pop() {
            // Read frame from position
            let mut frame = Vec::new();
            let mut current_pos = pos;
            for _ in 0..256 {  // Assume 256-sample frames
                frame.push(self.buffer[current_pos]);
                current_pos = (current_pos + 1) % self.capacity;
            }
            Some(frame)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_realtime_stream_creation() {
        let stream = RealtimeStream::new();
        assert_eq!(stream.get_state(), StreamState::Buffering);
    }

    #[test]
    fn test_quality_adaptation() {
        let mut stream = RealtimeStream::new();

        // High bandwidth scenario
        stream.update_network_stats(NetworkStats {
            bandwidth_mbps: 2.0,
            latency_ms: 20.0,
            ..Default::default()
        });
        assert_eq!(stream.get_quality_level(), 0);  // Cinema

        // Low bandwidth
        stream.update_network_stats(NetworkStats {
            bandwidth_mbps: 0.1,
            latency_ms: 100.0,
            ..Default::default()
        });
        assert_eq!(stream.get_quality_level(), 2);  // EcoBattery
    }

    #[test]
    fn test_low_latency_buffer() {
        let mut buf = LowLatencyBuffer::new(1024);
        let samples = vec![0.5, 0.3, 0.2];

        buf.add_frame(&samples, 50);
        assert!(buf.get_priority_frame().is_some());
    }
}
