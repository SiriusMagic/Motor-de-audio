//! convertidor: exporta una pista de audio de un contenedor MMPT a MP3.
//!
//! Solo para compartir: el motor nunca guarda MP3. Usa LAME (libmp3lame, LGPL-2.1)
//! a través de `lame-sys`. Las licencias están en `LICENCIAS.md`.
//!
//! Uso: `convertidor <entrada.mmpt> <salida.mp3> [kbps]`

use std::{env, fs, process};

mod lame;

use lame as ffi;
use mmpt_core::container::{Container, KIND_AUDIO};
use mmpt_core::gosbi::Pcm;

fn main() {
    if let Err(e) = run() {
        eprintln!("convertidor: {e}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 || args.len() > 4 {
        return Err("uso: convertidor <entrada.mmpt> <salida.mp3> [kbps]".into());
    }
    let kbps: i32 = match args.get(3) {
        Some(s) => s.parse().map_err(|_| "kbps no válido".to_string())?,
        None => 192,
    };
    let data = fs::read(&args[1]).map_err(|e| format!("leer entrada: {e}"))?;
    let container = Container::open(&data).map_err(|e| format!("contenedor: {e:?}"))?;
    let index = container
        .tracks()
        .iter()
        .position(|t| t.kind == KIND_AUDIO)
        .ok_or("el contenedor no tiene pista de audio")?;
    let pcm = container
        .decode_audio(index)
        .map_err(|e| format!("decodificar: {e:?}"))?;
    let mp3 = encode_mp3(&pcm, kbps)?;
    fs::write(&args[2], mp3).map_err(|e| format!("escribir salida: {e}"))?;
    Ok(())
}

/// Reduce una muestra de 16 o 24 bits a 16 bits con signo.
fn to_i16(sample: i32, bits: u8) -> i16 {
    let shifted = if bits > 16 { sample >> (bits - 16) } else { sample };
    shifted.clamp(i16::MIN as i32, i16::MAX as i32) as i16
}

/// Codifica PCM entrelazado a MP3 (CBR, `kbps`).
fn encode_mp3(pcm: &Pcm, kbps: i32) -> Result<Vec<u8>, String> {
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
            ffi::lame_encode_buffer_interleaved(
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
    let tail = unsafe { ffi::lame_encode_flush(enc.ptr, buf.as_mut_ptr(), buf.len() as i32) };
    if tail < 0 {
        return Err(format!("LAME falló al cerrar ({tail})"));
    }
    out.extend_from_slice(&buf[..tail as usize]);
    Ok(out)
}

/// Contexto de LAME que se libera al salir, también ante error.
struct Encoder {
    ptr: *mut ffi::lame_global_flags,
}

impl Encoder {
    fn new(sample_rate: u32, channels: u8, kbps: i32) -> Result<Self, String> {
        let ptr = unsafe { ffi::lame_init() };
        if ptr.is_null() {
            return Err("LAME no pudo reservar memoria".into());
        }
        let enc = Encoder { ptr };
        let mode = if channels == 1 {
            ffi::MPEG_MONO
        } else {
            ffi::MPEG_JOINT_STEREO
        };
        unsafe {
            check(ffi::lame_set_in_samplerate(enc.ptr, sample_rate as i32), "frecuencia")?;
            check(ffi::lame_set_num_channels(enc.ptr, channels as i32), "canales")?;
            check(ffi::lame_set_mode(enc.ptr, mode), "modo")?;
            check(ffi::lame_set_brate(enc.ptr, kbps), "velocidad")?;
            check(ffi::lame_set_quality(enc.ptr, 2), "calidad")?;
            check(ffi::lame_init_params(enc.ptr), "parámetros")?;
        }
        Ok(enc)
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            ffi::lame_close(self.ptr);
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
