//! Enlace mínimo a libmp3lame (LAME, LGPL-2.1), usando la biblioteca del sistema
//! sin modificarla. Solo las funciones que usa `convertidor`.
//!
//! La biblioteca se pide por su nombre de archivo: en Debian/Ubuntu es el paquete
//! `libmp3lame0`. No se compila LAME dentro de este crate.

#![allow(non_camel_case_types)]

use std::os::raw::{c_int, c_uchar};

use mmpt_core::gosbi::Pcm;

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

/// Reduce una muestra de 16 o 24 bits a 16 bits con signo.
fn to_i16(sample: i32, bits: u8) -> i16 {
    let shifted = if bits > 16 { sample >> (bits - 16) } else { sample };
    shifted.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

/// Codifica PCM entrelazado a MP3 (CBR, `kbps`).
pub fn encode_mp3(pcm: &Pcm, kbps: i32) -> Result<Vec<u8>, String> {
    if !(1..=2).contains(&pcm.channels) {
        return Err("solo se admiten mono o estéreo".into());
    }
    if pcm.bits != 16 && pcm.bits != 24 {
        return Err(format!("profundidad no admitida: {} bits", pcm.bits));
    }
    let channels = pcm.channels as usize;
    let mut samples: Vec<i16> = pcm.samples.iter().map(|&s| to_i16(s, pcm.bits)).collect();
    let frames = samples.len() / channels;
    samples.truncate(frames * channels);

    let enc = Encoder::new(pcm.sample_rate, pcm.channels, kbps)?;
    let mut out = Vec::new();
    // Tamaño recomendado por LAME: 1,25 * muestras + 7200 bytes.
    let chunk_frames = 1152 * 4;
    let mut buf = vec![0u8; chunk_frames * 5 / 4 + 7200];
    for chunk in samples.chunks(chunk_frames * channels) {
        let n = chunk.len() / channels;
        let written = unsafe {
            lame_encode_buffer_interleaved(
                enc.ptr,
                chunk.as_ptr() as *mut i16,
                n as i32,
                buf.as_mut_ptr(),
                buf.len() as i32,
            )
        };
        if written < 0 {
            return Err(format!("LAME falló al codificar ({written})"));
        }
        out.extend_from_slice(&buf[..written as usize]);
    }
    let tail = unsafe { lame_encode_flush(enc.ptr, buf.as_mut_ptr(), buf.len() as i32) };
    if tail < 0 {
        return Err(format!("LAME falló al cerrar ({tail})"));
    }
    out.extend_from_slice(&buf[..tail as usize]);
    Ok(out)
}

/// Contexto de LAME que se libera al salir, también ante error.
struct Encoder {
    ptr: *mut lame_global_flags,
}

impl Encoder {
    fn new(sample_rate: u32, channels: u8, kbps: i32) -> Result<Self, String> {
        let ptr = unsafe { lame_init() };
        if ptr.is_null() {
            return Err("LAME no pudo reservar memoria".into());
        }
        let enc = Encoder { ptr };
        let mode = if channels == 1 {
            MPEG_MONO
        } else {
            MPEG_JOINT_STEREO
        };
        unsafe {
            check(lame_set_in_samplerate(enc.ptr, sample_rate as i32), "frecuencia")?;
            check(lame_set_num_channels(enc.ptr, channels as i32), "canales")?;
            check(lame_set_mode(enc.ptr, mode), "modo")?;
            check(lame_set_brate(enc.ptr, kbps), "velocidad")?;
            check(lame_set_quality(enc.ptr, 2), "calidad")?;
            check(lame_init_params(enc.ptr), "parámetros")?;
        }
        Ok(enc)
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            lame_close(self.ptr);
        }
    }
}

fn check(code: i32, what: &str) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("LAME no aceptó {what} ({code})"))
    }
}
