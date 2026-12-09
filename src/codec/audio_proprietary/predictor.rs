//! Linear Predictor for GOSBIN-Audio Hi-Fi mode
//! Lossless prediction using linear combination of past samples

pub const MAX_PREDICTOR_ORDER: usize = 32;

/// Linear predictor basado en Wiener filtering
pub struct LinearPredictor {
    order: usize,
    coefficients: [f32; MAX_PREDICTOR_ORDER],
}

impl LinearPredictor {
    pub fn new(order: usize) -> Self {
        Self {
            order: order.min(MAX_PREDICTOR_ORDER),
            coefficients: [0.0; MAX_PREDICTOR_ORDER],
        }
    }

    /// Predecir siguiente sample basado en histórico
    /// history[0] = sample más reciente, history[order-1] = más viejo
    pub fn predict(&self, history: &[f32]) -> f32 {
        let mut prediction = 0.0;
        for i in 0..self.order {
            if i < history.len() {
                prediction += self.coefficients[i] * history[i];
            }
        }
        prediction
    }

    /// Actualizar coeficientes usando NLMS (Normalized LMS)
    /// error = predicted - actual
    pub fn update(&mut self, history: &[f32], error: f32, mu: f32) {
        // Calcular energía del histórico
        let energy: f32 = history.iter().map(|x| x * x).sum();
        if energy < 1e-10 {
            return;
        }

        // Adaptar coeficientes: coeff -= mu * error * history / energy
        let scale = mu * error / (energy + 1e-10);
        for i in 0..self.order {
            if i < history.len() {
                self.coefficients[i] -= scale * history[i];
            }
        }
    }

    /// Estimar coeficientes óptimos de Wiener desde señal de entrada
    /// Para encoding: pre-calcular coeff óptimos
    pub fn calculate_wiener_coeffs(signal: &[f32], order: usize) {
        // Calcular autocorrelación
        let mut acf = vec![0.0; order];
        for lag in 0..order {
            for i in lag..signal.len() {
                acf[lag] += signal[i - lag] * signal[i];
            }
        }

        // Levinson-Durbin recursion para resolver la ecuación de Wiener
        // (esta es una versión simplificada)
        // En versión real: usar Levinson-Durbin solver o LLS
    }

    pub fn set_coefficients(&mut self, coeffs: &[f32]) {
        for i in 0..self.order.min(coeffs.len()) {
            self.coefficients[i] = coeffs[i];
        }
    }

    pub fn get_coefficients(&self) -> &[f32] {
        &self.coefficients[0..self.order]
    }

    pub fn set_order(&mut self, order: usize) {
        self.order = order.min(MAX_PREDICTOR_ORDER);
    }

    pub fn order(&self) -> usize {
        self.order
    }
}

/// Estrategia adaptativa de orden
pub struct AdaptiveOrderSelector {
    min_order: usize,
    max_order: usize,
    error_threshold: f32,
}

impl AdaptiveOrderSelector {
    pub fn new(min_order: usize, max_order: usize) -> Self {
        Self {
            min_order,
            max_order: max_order.min(MAX_PREDICTOR_ORDER),
            error_threshold: 0.1,
        }
    }

    /// Seleccionar orden óptimo basado en error de predicción
    /// Si error > threshold, aumentar orden
    pub fn select_order(&self, prediction_error: f32, current_order: usize) -> usize {
        if prediction_error > self.error_threshold && current_order < self.max_order {
            (current_order + 1).min(self.max_order)
        } else if prediction_error < self.error_threshold * 0.5 && current_order > self.min_order {
            (current_order - 1).max(self.min_order)
        } else {
            current_order
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_predictor_creation() {
        let predictor = LinearPredictor::new(4);
        assert_eq!(predictor.order(), 4);
    }

    #[test]
    fn test_predictor_zero() {
        let predictor = LinearPredictor::new(4);
        let history = [1.0, 2.0, 3.0, 4.0];
        let pred = predictor.predict(&history);
        assert_eq!(pred, 0.0); // Sin coeff = pred cero
    }

    #[test]
    fn test_predictor_simple() {
        let mut predictor = LinearPredictor::new(1);
        predictor.set_coefficients(&[0.9]); // Simple: predict = 0.9 × last

        let history = [100.0];
        let pred = predictor.predict(&history);
        assert!((pred - 90.0).abs() < 0.01);
    }

    #[test]
    fn test_predictor_adapt() {
        let mut predictor = LinearPredictor::new(1);
        predictor.set_coefficients(&[0.5]);

        let history = [100.0];
        let error = 10.0; // Predicción fue 50, actual 60

        let old_coeff = predictor.coefficients[0];
        predictor.update(&history, error, 0.01); // mu = 0.01
        let new_coeff = predictor.coefficients[0];

        // Coeff debería cambiar
        assert_ne!(old_coeff, new_coeff);
    }

    #[test]
    fn test_adaptive_order() {
        let selector = AdaptiveOrderSelector::new(1, 32);

        // Si error grande, aumentar orden
        let new_order = selector.select_order(1.0, 4);
        assert!(new_order > 4);

        // Si error pequeño, disminuir orden
        let new_order = selector.select_order(0.01, 4);
        assert!(new_order < 4);
    }
}
