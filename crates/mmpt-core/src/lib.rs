//! mmpt-core: núcleo propio de audio y contenedor MMPT.
//!
//! Sin dependencias externas. Todo el código sale de especificaciones públicas
//! (o es propio); ver `FUTURO.md` en la raíz del repositorio.
//!
//! - [`container`]: contenedor MMPT v1 (pistas de audio y vídeo, índice al final).
//! - [`gosbi`]: códec de audio sin pérdida propio.
//! - [`dsp`]: transformadas (MDCT) para el códec con pérdida.
//! - [`video`]: bloques de vídeo (DCT 8x8, Huffman); en construcción.

pub mod container;
pub mod meta;
pub mod perfil;
pub mod v2;
pub mod dsp;
pub mod gosbi;
pub mod indice;
pub mod video;
