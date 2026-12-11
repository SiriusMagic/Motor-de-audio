//! Enlace mínimo a libmp3lame (LAME, LGPL-2.1), usando la biblioteca del sistema
//! sin modificarla. Solo las funciones que usa `convertidor`.
//!
//! La biblioteca se pide por su nombre de archivo: en Debian/Ubuntu es el paquete
//! `libmp3lame0`. No se compila LAME dentro de este crate.

#![allow(non_camel_case_types)]

use std::os::raw::{c_int, c_uchar};

#[repr(C)]
pub struct lame_global_flags {
    _private: [u8; 0],
}

pub const MPEG_MONO: c_int = 3;
pub const MPEG_JOINT_STEREO: c_int = 1;

#[link(name = ":libmp3lame.so.0", kind = "dylib")]
extern "C" {
    pub fn lame_init() -> *mut lame_global_flags;
    pub fn lame_close(gfp: *mut lame_global_flags) -> c_int;
    pub fn lame_set_in_samplerate(gfp: *mut lame_global_flags, rate: c_int) -> c_int;
    pub fn lame_set_num_channels(gfp: *mut lame_global_flags, channels: c_int) -> c_int;
    pub fn lame_set_mode(gfp: *mut lame_global_flags, mode: c_int) -> c_int;
    pub fn lame_set_brate(gfp: *mut lame_global_flags, kbps: c_int) -> c_int;
    pub fn lame_set_quality(gfp: *mut lame_global_flags, quality: c_int) -> c_int;
    pub fn lame_init_params(gfp: *mut lame_global_flags) -> c_int;
    pub fn lame_encode_buffer_interleaved(
        gfp: *mut lame_global_flags,
        pcm: *mut i16,
        num_samples: c_int,
        mp3buf: *mut c_uchar,
        mp3buf_size: c_int,
    ) -> c_int;
    pub fn lame_encode_flush(gfp: *mut lame_global_flags, mp3buf: *mut c_uchar, size: c_int) -> c_int;
}
