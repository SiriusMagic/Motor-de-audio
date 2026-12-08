//! Predictive coding for audio compression (FLAC-inspired)

use crate::Sample;

/// Prediction method
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PredictionMethod {
    /// No prediction
    None,
    /// Previous sample
    Previous,
    /// Linear: 2*s[n-1] - s[n-2]
    Linear,
    /// Quadratic: 3*s[n-1] - 3*s[n-2] + s[n-3]
    Quadratic,
}

/// Linear Predictor for FLAC-like predictive coding
pub struct LinearPredictor {
    order: usize,
    history: Vec<i32>,
    method: PredictionMethod,
}

impl LinearPredictor {
    /// Create predictor with given order
    pub fn new(order: usize) -> Self {
        assert!(order > 0 && order <= 4);
        Self {
            order,
            history: vec![0; order],
            method: PredictionMethod::Linear,
        }
    }

    /// Set prediction method
    pub fn set_method(&mut self, method: PredictionMethod) {
        self.method = method;
    }

    /// Predict next sample based on history
    pub fn predict(&self) -> i32 {
        match self.method {
            PredictionMethod::None => 0,
            PredictionMethod::Previous => {
                if !self.history.is_empty() {
                    self.history[0]
                } else {
                    0
                }
            }
            PredictionMethod::Linear => {
                if self.history.len() >= 2 {
                    2 * self.history[0] - self.history[1]
                } else if self.history.len() >= 1 {
                    self.history[0]
                } else {
                    0
                }
            }
            PredictionMethod::Quadratic => {
                if self.history.len() >= 3 {
                    3 * self.history[0] - 3 * self.history[1] + self.history[2]
                } else if self.history.len() >= 2 {
                    2 * self.history[0] - self.history[1]
                } else if self.history.len() >= 1 {
                    self.history[0]
                } else {
                    0
                }
            }
        }
    }

    /// Update history with new sample
    pub fn update(&mut self, sample: i32) {
        self.history.insert(0, sample);
        self.history.truncate(self.order);
    }

    /// Reset history
    pub fn reset(&mut self) {
        self.history.iter_mut().for_each(|h| *h = 0);
    }

    /// Get residual (error)
    pub fn residual(&self, sample: i32) -> i32 {
        sample - self.predict()
    }

    /// Encode residual (zig-zag encoding for better Huffman)
    pub fn encode_residual(residual: i32) -> u32 {
        if residual >= 0 {
            (residual as u32) << 1
        } else {
            ((-residual - 1) as u32) << 1 | 1
        }
    }

    /// Decode residual
    pub fn decode_residual(encoded: u32) -> i32 {
        if encoded & 1 == 0 {
            (encoded >> 1) as i32
        } else {
            -(((encoded >> 1) + 1) as i32)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predictor_linear() {
        let mut pred = LinearPredictor::new(2);
        pred.update(100);
        pred.update(102);
        let predicted = pred.predict();
        assert_eq!(predicted, 104); // 2*102 - 100
    }

    #[test]
    fn test_residual_encoding() {
        assert_eq!(LinearPredictor::encode_residual(5), 10);
        assert_eq!(LinearPredictor::decode_residual(10), 5);
        assert_eq!(LinearPredictor::encode_residual(-3), 5);
        assert_eq!(LinearPredictor::decode_residual(5), -3);
    }
}
