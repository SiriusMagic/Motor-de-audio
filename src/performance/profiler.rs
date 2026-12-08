//! Performance profiler for codec optimization

use std::time::Instant;

/// Performance profiler
pub struct Profiler {
    start_time: Instant,
    checkpoints: Vec<(String, Instant)>,
}

impl Profiler {
    /// Create new profiler
    pub fn new() -> Self {
        Self {
            start_time: Instant::now(),
            checkpoints: Vec::new(),
        }
    }

    /// Mark a checkpoint
    pub fn checkpoint(&mut self, name: &str) {
        self.checkpoints.push((name.to_string(), Instant::now()));
    }

    /// Get elapsed time since start (ms)
    pub fn elapsed_ms(&self) -> f32 {
        self.start_time.elapsed().as_secs_f32() * 1000.0
    }

    /// Get time since last checkpoint (ms)
    pub fn since_last_checkpoint_ms(&self) -> f32 {
        if let Some((_, last_time)) = self.checkpoints.last() {
            last_time.elapsed().as_secs_f32() * 1000.0
        } else {
            self.elapsed_ms()
        }
    }

    /// Print report
    pub fn report(&self) {
        println!("=== Performance Profile ===");
        println!("Total time: {:.2} ms\n", self.elapsed_ms());

        if !self.checkpoints.is_empty() {
            println!("Checkpoints:");
            let mut prev_time = self.start_time;
            for (i, (name, time)) in self.checkpoints.iter().enumerate() {
                let delta = time.duration_since(prev_time).as_secs_f32() * 1000.0;
                let total = time.duration_since(self.start_time).as_secs_f32() * 1000.0;
                println!("  {}. {} - {:.2}ms delta, {:.2}ms total", i + 1, name, delta, total);
                prev_time = *time;
            }
        }
    }
}

/// Re-export PerfMetrics for convenience
pub use super::PerfMetrics;

impl Default for Profiler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_profiler() {
        let mut prof = Profiler::new();
        thread::sleep(Duration::from_millis(10));
        prof.checkpoint("first");
        thread::sleep(Duration::from_millis(10));
        prof.checkpoint("second");

        assert!(prof.elapsed_ms() >= 20.0);
        assert!(prof.since_last_checkpoint_ms() < 5.0);
    }
}
