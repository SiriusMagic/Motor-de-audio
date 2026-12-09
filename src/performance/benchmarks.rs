//! Codec benchmarking suite for performance analysis

pub struct CodecBenchmark {
    name: String,
    iterations: usize,
}

impl CodecBenchmark {
    pub fn new(name: &str, iterations: usize) -> Self {
        Self {
            name: name.to_string(),
            iterations,
        }
    }

    /// Benchmark audio encoding
    pub fn benchmark_audio_encode(&self, data: &[u8]) -> BenchmarkResult {
        let mut total_time = 0u128;
        let mut min_time = u128::MAX;
        let mut max_time = 0u128;

        for _ in 0..self.iterations {
            let start = std::time::Instant::now();
            let _ = Self::encode_dummy(data);
            let elapsed = start.elapsed().as_micros();

            total_time += elapsed;
            min_time = min_time.min(elapsed);
            max_time = max_time.max(elapsed);
        }

        let avg_time = total_time / self.iterations as u128;

        BenchmarkResult {
            name: format!("{}_encode", self.name),
            iterations: self.iterations,
            avg_time_us: avg_time,
            min_time_us: min_time,
            max_time_us: max_time,
            throughput_mbps: Self::calculate_throughput(data.len(), avg_time),
        }
    }

    /// Benchmark audio decoding
    pub fn benchmark_audio_decode(&self, data: &[u8]) -> BenchmarkResult {
        let mut total_time = 0u128;
        let mut min_time = u128::MAX;
        let mut max_time = 0u128;

        for _ in 0..self.iterations {
            let start = std::time::Instant::now();
            let _ = Self::decode_dummy(data);
            let elapsed = start.elapsed().as_micros();

            total_time += elapsed;
            min_time = min_time.min(elapsed);
            max_time = max_time.max(elapsed);
        }

        let avg_time = total_time / self.iterations as u128;

        BenchmarkResult {
            name: format!("{}_decode", self.name),
            iterations: self.iterations,
            avg_time_us: avg_time,
            min_time_us: min_time,
            max_time_us: max_time,
            throughput_mbps: Self::calculate_throughput(data.len(), avg_time),
        }
    }

    fn encode_dummy(data: &[u8]) -> Vec<u8> {
        let mut output = Vec::with_capacity(data.len());
        output.extend_from_slice(data);
        output
    }

    fn decode_dummy(data: &[u8]) -> Vec<u8> {
        let mut output = Vec::with_capacity(data.len());
        output.extend_from_slice(data);
        output
    }

    fn calculate_throughput(bytes: usize, time_us: u128) -> f64 {
        if time_us == 0 {
            return 0.0;
        }
        let bytes_mb = bytes as f64 / (1024.0 * 1024.0);
        let time_secs = time_us as f64 / 1_000_000.0;
        bytes_mb / time_secs
    }
}

/// Result of a single benchmark run
#[derive(Debug, Clone)]
pub struct BenchmarkResult {
    pub name: String,
    pub iterations: usize,
    pub avg_time_us: u128,
    pub min_time_us: u128,
    pub max_time_us: u128,
    pub throughput_mbps: f64,
}

impl BenchmarkResult {
    pub fn print(&self) {
        println!(
            "{}: {} iterations, avg {} μs, min {} μs, max {} μs, {:.2} MB/s",
            self.name, self.iterations, self.avg_time_us, self.min_time_us, self.max_time_us, self.throughput_mbps
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_benchmark_creation() {
        let _bench = CodecBenchmark::new("test", 10);
    }

    #[test]
    fn test_audio_encode_benchmark() {
        let bench = CodecBenchmark::new("audio", 5);
        let data = vec![100u8; 1024];
        let result = bench.benchmark_audio_encode(&data);

        assert_eq!(result.iterations, 5);
        assert!(result.avg_time_us >= 0);
        assert!(result.min_time_us <= result.avg_time_us || result.avg_time_us == 0);
        assert!(result.max_time_us >= result.avg_time_us || result.avg_time_us == 0);
    }

    #[test]
    fn test_audio_decode_benchmark() {
        let bench = CodecBenchmark::new("audio", 5);
        let data = vec![100u8; 1024];
        let result = bench.benchmark_audio_decode(&data);

        assert_eq!(result.iterations, 5);
        assert!(result.throughput_mbps >= 0.0);
    }

    #[test]
    fn test_benchmark_throughput_calculation() {
        let bench = CodecBenchmark::new("test", 1);
        let data = vec![100u8; 1024 * 1024]; // 1 MB

        let result = bench.benchmark_audio_encode(&data);
        assert!(result.throughput_mbps > 0.0);
    }
}
