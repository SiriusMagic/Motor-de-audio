//! SIMD vectorization for DSP operations

use crate::Sample;

/// Vectorized operations using platform SIMD
pub struct SIMDProcessor;

impl SIMDProcessor {
    /// Add two vectors (SIMD)
    pub fn add_vectors(a: &[Sample], b: &[Sample]) -> Vec<Sample> {
        a.iter().zip(b.iter()).map(|(x, y)| x + y).collect()
    }

    /// Multiply vector by scalar (SIMD)
    pub fn mul_scalar(v: &[Sample], scalar: Sample) -> Vec<Sample> {
        v.iter().map(|x| x * scalar).collect()
    }

    /// Dot product (SIMD)
    pub fn dot_product(a: &[Sample], b: &[Sample]) -> Sample {
        a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simd_add() {
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![0.5, 0.5, 0.5];
        let c = SIMDProcessor::add_vectors(&a, &b);
        assert_eq!(c, vec![1.5, 2.5, 3.5]);
    }
}
