//! GOSBIN-Video Codec - Codec de video propietario para MMPT5
//!
//! Implementación de codec de video desde cero con:
//! - DCT (Discrete Cosine Transform)
//! - Huffman entropy coding
//! - Motion estimation para P-frames
//! - Soporte para I-Frame, P-Frame, B-Frame

pub mod dct;
pub mod huffman;
pub mod motion;
pub mod encoder;
pub mod decoder;
pub mod simd_dct;
pub mod p_frame;
pub mod b_frame;

pub use dct::*;
pub use huffman::*;
pub use motion::*;
pub use encoder::*;
pub use decoder::*;
pub use simd_dct::*;
pub use p_frame::{PFrameEncoder, PFrameDecoder};
pub use b_frame::{BFrameEncoder, BFrameDecoder};
