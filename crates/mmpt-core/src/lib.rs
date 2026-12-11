//! mmpt-core: núcleo propio de audio y contenedor MMPT.
//!
//! Sin dependencias externas. Todo el código sale de especificaciones públicas
//! (o es propio); ver `FUTURO.md` en la raíz del repositorio.
//!
//! - [`container`]: contenedor MMPT v1 (pistas de audio y vídeo, índice al final).
//! - [`gosbi`]: códec de audio sin pérdida propio.
//! - [`dsp`]: transformadas (MDCT) para el códec con pérdida.
//! - [`video`]: códec de vídeo propio GSBV y su pista `VIDF` (`.mmpt5`).
//! - [`escritor`]: escritor del contenedor v2 por partes (archivos grandes).

pub mod container;
pub mod meta;
pub mod perfil;
pub mod v2;
pub mod escritor;
pub mod dsp;
pub mod gosbi;
pub mod indice;
pub mod video;
