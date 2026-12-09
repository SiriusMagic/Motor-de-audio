//! GOSBIN-Audio - Codec de Audio 100% Propietario
//!
//! Puro Rust, sin dependencias externas, sin garbage collector
//! Tres modos: Hi-Fi (lossless), Balanced (lossy), ECO (ultra-low bitrate)

pub mod rice;
pub mod predictor;
pub mod hifi_codec;
pub mod balanced_codec;
pub mod eco_codec;

pub use rice::{RiceEncoder, RiceDecoder};
pub use predictor::LinearPredictor;
pub use hifi_codec::{HiFiEncoder, HiFiDecoder};
