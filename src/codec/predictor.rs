//! Predictive coding for audio compression

use crate::Sample;

/// Linear Predictor for FLAC-like predictive coding
pub struct LinearPredictor {
    /// Order of predictor (1-4)
    order: usize,
    /// Prediction coefficients
    coeffs: Vec<i16>,
}

impl LinearPredictor {
    /// Create predictor with given order
    pub fn new(order: usize) -> Self {
        assert!(order > 0 && order <= 4);
        Self {
            order,
            coeffs: vec![0; order],
        }
    }

    /// Predict next sample based on history
    pub fn predict(&self, history: &[Sample]) -> Sample {
        let mut sum = 0i32;
        for (i, &coeff) in self.coeffs.iter().enumerate() {
            if i < history.len() {
                sum += history[i] as i32 * coeff as i32;
            }
        }
        (sum >> 15) as Sample
    }

    /// Update predictor with new sample
    pub fn update(&mut self, _sample: Sample) {
        // Adaptive coefficient update (future optimization)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predictor_creation() {
        let _pred = LinearPredictor::new(2);
    }
}
