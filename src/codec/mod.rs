//! MMPT2 audio codec + MMPT5 video codec + GOSBIN-Audio (100% proprietary)

pub mod encoder;
pub mod decoder;
pub mod predictor;
pub mod quantizer;
pub mod entropy;
pub mod modes;
pub mod eco;
pub mod lossy;
pub mod hifi_codec;
pub mod video;
pub mod audio_proprietary;

pub use encoder::Encoder;
pub use decoder::Decoder;
pub use modes::{HiFiEncoder, HiFiDecoder, BalancedEncoder, BalancedDecoder, EcoEncoder, EcoDecoder};
pub use eco::EcoBatteryQuantizer;
pub use lossy::PsychoacousticQuantizer;

use crate::Sample;

/// Generic encoder trait
pub trait AudioEncoder {
    /// Encode samples
    fn encode(&mut self, samples: &[Sample]) -> Vec<u8>;
}

/// Generic decoder trait
pub trait AudioDecoder {
    /// Decode bitstream
    fn decode(&mut self, bitstream: &[u8]) -> Vec<Sample>;
}
