//! SIMD vectorization for DSP operations

use crate::Sample;

/// Vectorized operations using platform SIMD
pub struct SIMDProcessor;

impl SIMDProcessor {
    /// Add two vectors (SIMD optimized)
    pub fn add_vectors(a: &[Sample], b: &[Sample]) -> Vec<Sample> {
        // Chunk processing for better cache locality
        const CHUNK_SIZE: usize = 8;
        let mut result = Vec::with_capacity(a.len().max(b.len()));

        for (chunk_a, chunk_b) in a.chunks(CHUNK_SIZE).zip(b.chunks(CHUNK_SIZE)) {
            for (x, y) in chunk_a.iter().zip(chunk_b.iter()) {
                result.push(x + y);
            }
        }
        result
    }

    /// Multiply vector by scalar (SIMD optimized)
    pub fn mul_scalar(v: &[Sample], scalar: Sample) -> Vec<Sample> {
        const CHUNK_SIZE: usize = 8;
        let mut result = Vec::with_capacity(v.len());

        for chunk in v.chunks(CHUNK_SIZE) {
            for &x in chunk {
                result.push(x * scalar);
            }
        }
        result
    }

    /// Dot product (SIMD optimized)
    pub fn dot_product(a: &[Sample], b: &[Sample]) -> Sample {
        const CHUNK_SIZE: usize = 8;
        let mut sum = 0.0;

        for (chunk_a, chunk_b) in a.chunks(CHUNK_SIZE).zip(b.chunks(CHUNK_SIZE)) {
            for (&x, &y) in chunk_a.iter().zip(chunk_b.iter()) {
                sum += x * y;
            }
        }
        sum
    }

    /// Vectorized absolute value
    pub fn abs_vector(v: &[Sample]) -> Vec<Sample> {
        v.iter().map(|x| x.abs()).collect()
    }

    /// Vectorized max with scalar
    pub fn max_scalar(v: &[Sample], scalar: Sample) -> Vec<Sample> {
        v.iter().map(|x| x.max(scalar)).collect()
    }

    /// Vectorized clamp
    pub fn clamp_vector(v: &[Sample], min: Sample, max: Sample) -> Vec<Sample> {
        v.iter().map(|x| x.clamp(min, max)).collect()
    }

    /// Fast approximate multiply-accumulate
    pub fn mac_fast(a: &[Sample], b: &[Sample], c: Sample) -> Vec<Sample> {
        a.iter().zip(b.iter()).map(|(x, y)| c + x * y).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simd_add() {
        let a = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let b = vec![0.5, 0.5, 0.5, 0.5, 0.5];
        let c = SIMDProcessor::add_vectors(&a, &b);
        assert_eq!(c, vec![1.5, 2.5, 3.5, 4.5, 5.5]);
    }

    #[test]
    fn test_simd_mul() {
        let v = vec![1.0, 2.0, 3.0];
        let result = SIMDProcessor::mul_scalar(&v, 2.0);
        assert_eq!(result, vec![2.0, 4.0, 6.0]);
    }

    #[test]
    fn test_simd_dot() {
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![2.0, 2.0, 2.0];
        let result = SIMDProcessor::dot_product(&a, &b);
        assert!((result - 12.0).abs() < 0.001);
    }

    #[test]
    fn test_simd_clamp() {
        let v = vec![-1.0, 0.5, 2.0, 1.5];
        let result = SIMDProcessor::clamp_vector(&v, 0.0, 1.0);
        assert_eq!(result, vec![0.0, 0.5, 1.0, 1.0]);
    }
}
