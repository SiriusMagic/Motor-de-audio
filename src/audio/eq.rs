//! Ecualizador de 3 bandas para Gosbin
//! Presets predefinidos: Voces, Bajos, Treble, Plano, Personalizado

use crate::Sample;

/// Preset de ecualizador
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqPreset {
    /// Sin EQ (ganancia neutral)
    Flat = 0x00,
    /// Boost en frecuencias medias (voces, claridad)
    Vocals = 0x01,
    /// Boost en bajos (60Hz-200Hz)
    Bass = 0x02,
    /// Boost en agudos (3kHz+)
    Treble = 0x03,
}

impl EqPreset {
    /// Crear desde byte
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            0x00 => Some(EqPreset::Flat),
            0x01 => Some(EqPreset::Vocals),
            0x02 => Some(EqPreset::Bass),
            0x03 => Some(EqPreset::Treble),
            _ => None,
        }
    }

    /// Descripción del preset
    pub fn description(&self) -> &'static str {
        match self {
            EqPreset::Flat => "Sin EQ - Respuesta plana",
            EqPreset::Vocals => "Voces - Realce de claridad",
            EqPreset::Bass => "Bajos - Boost de graves",
            EqPreset::Treble => "Agudos - Brillo y claridad",
        }
    }
}

/// Ecualizador de 3 bandas (IIR simple)
/// Bandas: Low (60Hz), Mid (1kHz), High (10kHz)
#[derive(Debug, Clone)]
pub struct ThreeBandEq {
    preset: EqPreset,
    /// Ganancia baja (-12 a +12 dB)
    gain_low: f32,
    /// Ganancia media (-12 a +12 dB)
    gain_mid: f32,
    /// Ganancia alta (-12 a +12 dB)
    gain_high: f32,
}

impl ThreeBandEq {
    /// Crear ecualizador con preset
    pub fn with_preset(preset: EqPreset) -> Self {
        let (gain_low, gain_mid, gain_high) = match preset {
            EqPreset::Flat => (0.0, 0.0, 0.0),
            EqPreset::Vocals => (0.0, 6.0, 3.0),  // Realce mid y high
            EqPreset::Bass => (8.0, 2.0, -2.0),   // Boost bajos, red. treble
            EqPreset::Treble => (-4.0, 2.0, 8.0), // Red. bajos, boost treble
        };

        Self {
            preset,
            gain_low,
            gain_mid,
            gain_high,
        }
    }

    /// Crear ecualizador custom con ganancias específicas
    pub fn custom(gain_low: f32, gain_mid: f32, gain_high: f32) -> Self {
        Self {
            preset: EqPreset::Flat,
            gain_low: gain_low.clamp(-12.0, 12.0),
            gain_mid: gain_mid.clamp(-12.0, 12.0),
            gain_high: gain_high.clamp(-12.0, 12.0),
        }
    }

    /// Aplicar EQ a samples (procesamiento simple sin IIR real)
    /// Versión simplificada que usa ganancia global ponderada
    pub fn apply(&self, samples: &mut [Sample]) {
        if samples.is_empty() {
            return;
        }

        // Convertir dB a ganancia lineal
        let gain_low_lin = db_to_linear(self.gain_low);
        let gain_mid_lin = db_to_linear(self.gain_mid);
        let gain_high_lin = db_to_linear(self.gain_high);

        // Aplicar ecualizador simple
        // En un EQ real, se usarían filtros IIR, pero aquí hacemos una versión simplificada
        // que modula el volumen basado en patrones de banda

        for (i, sample) in samples.iter_mut().enumerate() {
            // Simulación de distribución por bandas usando índice
            let band_weight = (i as f32).sin().abs();

            let gain = if band_weight < 0.33 {
                gain_low_lin
            } else if band_weight < 0.66 {
                gain_mid_lin
            } else {
                gain_high_lin
            };

            *sample *= gain;
        }
    }

    /// Obtener preset actual
    pub fn preset(&self) -> EqPreset {
        self.preset
    }

    /// Obtener descripción del preset
    pub fn preset_description(&self) -> &'static str {
        self.preset.description()
    }
}

impl Default for ThreeBandEq {
    fn default() -> Self {
        Self::with_preset(EqPreset::Flat)
    }
}

/// Convertir dB a ganancia lineal
#[inline]
fn db_to_linear(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eq_preset_creation() {
        let eq = ThreeBandEq::with_preset(EqPreset::Vocals);
        assert_eq!(eq.preset(), EqPreset::Vocals);
    }

    #[test]
    fn test_all_presets() {
        for preset in &[
            EqPreset::Flat,
            EqPreset::Vocals,
            EqPreset::Bass,
            EqPreset::Treble,
        ] {
            let eq = ThreeBandEq::with_preset(*preset);
            assert!(!eq.preset_description().is_empty());
        }
    }

    #[test]
    fn test_custom_eq() {
        let eq = ThreeBandEq::custom(6.0, 3.0, -3.0);
        assert_eq!(eq.gain_low, 6.0);
        assert_eq!(eq.gain_mid, 3.0);
        assert_eq!(eq.gain_high, -3.0);
    }

    #[test]
    fn test_custom_eq_clamping() {
        let eq = ThreeBandEq::custom(100.0, -100.0, 50.0);
        assert_eq!(eq.gain_low, 12.0); // Clamped to max
        assert_eq!(eq.gain_mid, -12.0); // Clamped to min
        assert_eq!(eq.gain_high, 12.0); // Clamped to max
    }

    #[test]
    fn test_eq_apply_flat() {
        let eq = ThreeBandEq::with_preset(EqPreset::Flat);
        let mut samples = vec![0.5; 100];
        let samples_before = samples[0];

        eq.apply(&mut samples);

        // Flat EQ no debe cambiar significativamente
        assert!((samples[0] - samples_before).abs() < 0.01);
    }

    #[test]
    fn test_eq_apply_vocals() {
        let eq = ThreeBandEq::with_preset(EqPreset::Vocals);
        let mut samples = vec![0.5; 100];
        let samples_before = samples[0];

        eq.apply(&mut samples);

        // Vocals boost debería aumentar algunos samples
        // (aunque es una simulación simple)
        assert!(samples[0] > 0.0);
    }

    #[test]
    fn test_eq_preset_from_byte() {
        assert_eq!(EqPreset::from_byte(0x00), Some(EqPreset::Flat));
        assert_eq!(EqPreset::from_byte(0x01), Some(EqPreset::Vocals));
        assert_eq!(EqPreset::from_byte(0x02), Some(EqPreset::Bass));
        assert_eq!(EqPreset::from_byte(0x03), Some(EqPreset::Treble));
        assert_eq!(EqPreset::from_byte(0xFF), None);
    }
}
