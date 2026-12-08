//! Multithreaded processing with work stealing

use rayon::prelude::*;
use crate::Sample;

/// Parallel frame processor
pub struct FrameProcessor;

impl FrameProcessor {
    /// Process multiple frames in parallel
    pub fn process_frames_parallel<F>(frames: Vec<Vec<Sample>>, f: F) -> Vec<Vec<Sample>>
    where
        F: Fn(Vec<Sample>) -> Vec<Sample> + Send + Sync,
    {
        frames.into_par_iter().map(f).collect()
    }

    /// Process buffer in parallel chunks
    pub fn process_chunks_parallel<F>(
        samples: Vec<Sample>,
        chunk_size: usize,
        f: F,
    ) -> Vec<Sample>
    where
        F: Fn(&[Sample]) -> Vec<Sample> + Send + Sync,
    {
        samples
            .chunks(chunk_size)
            .par_bridge()
            .flat_map(|chunk| f(chunk))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parallel_processing() {
        let frames = vec![vec![1.0, 2.0], vec![3.0, 4.0]];
        let result = FrameProcessor::process_frames_parallel(frames, |f| {
            f.iter().map(|x| x * 2.0).collect()
        });
        assert_eq!(result[0], vec![2.0, 4.0]);
    }
}
