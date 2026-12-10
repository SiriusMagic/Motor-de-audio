#![warn(missing_docs)]

//! # Motor de Audio - MMPT (Modular Multimedia Platform Technology)
//!
//! Codec propietario modular con soporte para kit-based metadata embedding.
//! MMPT2 (audio) con compresión Hi-Fi/Balanceado/ECO.
//! Diseñado para streaming de alta calidad, baja latencia y búsqueda local ultra-rápida.

pub mod format;
pub mod container;
pub mod gosbi;
pub mod io;
pub mod codec;
pub mod audio;
pub mod streaming;
pub mod performance;
pub mod utils;
pub mod errors;
pub mod search;
pub mod api;
pub mod transport;
pub mod memory;
pub mod android;
pub mod storage;

pub use format::mmpt2::*;
pub use errors::{Error, Result};
pub use api::channels::{AudioEngine, AudioController};
pub use api::{AudioCommand, AudioResponse, TransportMode};

/// Audio sample type (32-bit floating point)
pub type Sample = f32;

/// Sample rate in Hz
pub type SampleRate = u32;

/// Modo de compresión MMPT2
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompressionMode {
    /// Hi-Fi: Lossless, 320kbps+, calidad máxima
    HiFi = 0x00,
    /// Balanceado: Lossy perceptual, 128-192kbps
    Balanced = 0x01,
    /// Ahorro Batería: Ultra-low bitrate, 48-64kbps
    EcoBattery = 0x02,
}

/// Modo de reproducción / Caso de uso
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackMode {
    /// Normal: Sin restricciones de volumen
    Normal = 0x00,
    /// Dormilón: Volumen limitado a 10% + timer de apagado
    Sleep = 0x01,
}

impl CompressionMode {
    /// Crear desde byte
    pub fn from_byte(b: u8) -> Result<Self> {
        match b {
            0x00 => Ok(CompressionMode::HiFi),
            0x01 => Ok(CompressionMode::Balanced),
            0x02 => Ok(CompressionMode::EcoBattery),
            _ => Err(Error::InvalidCompressionMode(b)),
        }
    }

    /// Bitrate recomendado en kbps
    pub fn recommended_bitrate(&self) -> u32 {
        match self {
            CompressionMode::HiFi => 320,
            CompressionMode::Balanced => 192,
            CompressionMode::EcoBattery => 64,
        }
    }

    /// Sample rate recomendado en Hz
    pub fn recommended_sample_rate(&self) -> SampleRate {
        match self {
            CompressionMode::HiFi => 48000,
            CompressionMode::Balanced => 44100,
            CompressionMode::EcoBattery => 22050,
        }
    }
}

/// Configuración para operaciones de codec
#[derive(Debug, Clone)]
pub struct Config {
    /// Modo de compresión
    pub compression_mode: CompressionMode,
    /// Sample rate en Hz
    pub sample_rate: SampleRate,
    /// Número de canales (1=mono, 2=stereo)
    pub channels: u8,
    /// Bit depth (16, 24, 32)
    pub bit_depth: u8,
    /// Tamaño de buffer para procesamiento
    pub buffer_size: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            compression_mode: CompressionMode::Balanced,
            sample_rate: 44100,
            channels: 2,
            bit_depth: 16,
            buffer_size: 4096,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compression_mode_conversion() {
        assert_eq!(CompressionMode::from_byte(0x00).unwrap(), CompressionMode::HiFi);
        assert_eq!(CompressionMode::from_byte(0x01).unwrap(), CompressionMode::Balanced);
        assert_eq!(CompressionMode::from_byte(0x02).unwrap(), CompressionMode::EcoBattery);
        assert!(CompressionMode::from_byte(0xFF).is_err());
    }

    #[test]
    fn test_bitrate_recommendations() {
        assert_eq!(CompressionMode::HiFi.recommended_bitrate(), 320);
        assert_eq!(CompressionMode::Balanced.recommended_bitrate(), 192);
        assert_eq!(CompressionMode::EcoBattery.recommended_bitrate(), 64);
    }

    #[test]
    fn test_config_default() {
        let cfg = Config::default();
        assert_eq!(cfg.compression_mode, CompressionMode::Balanced);
        assert_eq!(cfg.sample_rate, 44100);
        assert_eq!(cfg.channels, 2);
        assert_eq!(cfg.bit_depth, 16);
    }
}
