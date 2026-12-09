//! Loudness normalization para mantener volumen consistente entre canciones

use crate::Sample;

/// Normalizador de volumen para Gosbin
/// Mantiene volumen consistente entre canciones independientemente del codec
#[derive(Debug, Clone)]
pub struct LoudnessNormalizer {
    /// Target loudness en dB (referencia: -14 LUFS para streaming)
    target_loudness_db: f32,
    /// Peak loudness leído del metadata MMPT2 (si disponible)
    peak_loudness_db: Option<f32>,
}

impl LoudnessNormalizer {
    /// Crear normalizador con target loudness
    pub fn new(target_loudness_db: f32) -> Self {
        Self {
            target_loudness_db,
            peak_loudness_db: None,
        }
    }

    /// Establecer loudness del archivo actual (desde metadata MMPT2)
    pub fn set_peak_loudness(&mut self, peak_db: f32) {
        self.peak_loudness_db = Some(peak_db);
    }

    /// Normalizar samples según loudness
    /// Aplica ganancia para llevar al target loudness
    pub fn normalize(&self, samples: &mut [Sample]) {
        if samples.is_empty() {
            return;
        }

        // Si no hay metadata de loudness, usar RMS estimation
        let loudness_db = self.peak_loudness_db.unwrap_or_else(|| self.estimate_loudness(samples));

        // Calcular ganancia necesaria
        let gain_db = self.target_loudness_db - loudness_db;
        let gain_linear = db_to_linear(gain_db);

        // Aplicar ganancia (con clipping safety)
        for sample in samples.iter_mut() {
            let adjusted = (*sample) * gain_linear;
            // Soft clipping para evitar distorsión
            *sample = soft_clip(adjusted);
        }
    }

    /// Estimar loudness desde RMS (para cuando no hay metadata)
    fn estimate_loudness(&self, samples: &[Sample]) -> f32 {
        if samples.is_empty() {
            return 0.0;
        }

        let rms = {
            let sum_squares: f32 = samples.iter().map(|s| s * s).sum();
            (sum_squares / samples.len() as f32).sqrt()
        };

        // Convertir RMS a dB (referencia: 1.0)
        let db = 20.0 * rms.abs().log10();
        db.clamp(-80.0, 0.0)
    }
}

impl Default for LoudnessNormalizer {
    fn default() -> Self {
        // -14 LUFS es el standard de la industria (Spotify, Apple Music, etc)
        Self::new(-14.0)
    }
}

/// Convertir dB a ganancia lineal
#[inline]
fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

/// Soft clipping para evitar clipping duro
#[inline]
fn soft_clip(x: f32) -> f32 {
    if x > 1.0 {
        1.0 - (-2.0 * (x - 1.0)).exp()
    } else if x < -1.0 {
        -1.0 + (-2.0 * (-x - 1.0)).exp()
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_loudness_normalizer_creation() {
        let normalizer = LoudnessNormalizer::new(-14.0);
        assert_eq!(normalizer.target_loudness_db, -14.0);
    }

    #[test]
    fn test_loudness_normalization() {
        let mut normalizer = LoudnessNormalizer::new(-14.0);
        normalizer.set_peak_loudness(-20.0); // Archivo más silencioso

        // Crear samples de prueba
        let mut samples = vec![0.5; 1000];
        let samples_before = samples[0];

        normalizer.normalize(&mut samples);

        // Después de normalizar, los samples deben ser más fuertes
        assert!(samples[0] > samples_before);
    }

    #[test]
    fn test_soft_clipping() {
        // Valores dentro del rango (sin clipping)
        assert_eq!(soft_clip(0.5), 0.5);
        assert_eq!(soft_clip(-0.5), -0.5);

        // Valores fuera del rango (con soft clipping)
        let clipped_high = soft_clip(2.0);
        assert!(clipped_high < 2.0);
        assert!(clipped_high > 0.0);

        let clipped_low = soft_clip(-2.0);
        assert!(clipped_low > -2.0);
        assert!(clipped_low < 0.0);
    }

    #[test]
    fn test_rms_estimation() {
        let normalizer = LoudnessNormalizer::default();

        // Silence
        let silence = vec![0.0; 1000];
        let loudness_silence = normalizer.estimate_loudness(&silence);
        assert!(loudness_silence < -50.0);

        // 0.1 amplitude sine-like signal
        let signal: Vec<f32> = (0..1000)
            .map(|i| 0.1 * ((i as f32 * 0.01).sin()))
            .collect();
        let loudness_signal = normalizer.estimate_loudness(&signal);
        assert!(loudness_signal > loudness_silence);
    }
}
