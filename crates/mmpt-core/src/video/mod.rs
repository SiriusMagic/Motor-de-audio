//! Vídeo propio de los `.mmpt5`: códec GSBV y su pista `VIDF`.
//!
//! - [`gsbv`]: codificador y decodificador (cuadros I y P, movimiento a medio píxel, entropía aritmética).
//! - [`vidf`]: disposición de la pista dentro del contenedor (cabecera, cuadros, índice, pie).
//! - [`cuadro`]: imagen YUV 4:2:0 con borde.
//! - [`transformada`] y [`rango`]: DCT 8x8 entera y codificador aritmético binario.

pub mod cuadro;
pub mod gsbv;
pub mod rango;
pub mod transformada;
pub mod vidf;
