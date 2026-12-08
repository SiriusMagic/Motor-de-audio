//! MPT4.5 codec - encoder and decoder implementation

pub mod encoder;
pub mod decoder;
pub mod predictor;
pub mod quantizer;
pub mod entropy;
pub mod lossy;
pub mod eco;

pub use encoder::Encoder;
pub use decoder::Decoder;
pub use lossy::PsychoacousticQuantizer;
pub use eco::EcoBatteryQuantizer;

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
