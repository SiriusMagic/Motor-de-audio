//! mmpt-core: núcleo propio de audio y contenedor MMPT.
//!
//! Sin dependencias externas. Todo el código sale de especificaciones públicas
//! (o es propio); ver `FUTURO.md` en la raíz del repositorio.
//!
//! - [`container`]: contenedor MMPT v1 (pistas de audio y vídeo, índice al final).
//! - [`gosbi`]: códec de audio sin pérdida propio.
//! - [`flac`]: lector FLAC propio, probado contra ffmpeg.
//! - [`dsp`]: transformadas (MDCT) para el códec con pérdida.

pub mod container;
pub mod dsp;
pub mod flac;
pub mod gosbi;
