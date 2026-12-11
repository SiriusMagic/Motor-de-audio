//! Lector WAV propio (RIFF/WAVE, PCM entero de 8, 16, 24 y 32 bits).
//!
//! Escrito desde la especificación pública RIFF/WAVE (formato PCM y
//! WAVE_FORMAT_EXTENSIBLE). Sin código de terceros.
//!
//! Reglas: si la cabecera o los datos no cuadran con lo declarado, se devuelve
//! error; nunca se devuelve audio parcial en silencio. Los bytes que siguen al
//! final declarado de RIFF se ignoran.
//!
//! Muestras: 8 bits se guardan con signo (`u8 - 128`), el resto en complemento
//! a dos con la misma escala que el fichero.

use mmpt_core::gosbi::Pcm;

pub type Result<T> = std::result::Result<T, WavError>;

/// Error al leer un WAV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavError {
    /// Falta `RIFF` o `WAVE`.
    BadMagic,
    /// Cabecera o campo con valor no válido.
    BadHeader(&'static str),
    /// Los datos terminan antes de lo que declara la cabecera.
    Truncated,
    /// Válido en WAV pero fuera de lo que soporta este lector (p. ej. float).
    Unsupported(&'static str),
}

impl std::fmt::Display for WavError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WavError::BadMagic => write!(f, "falta la firma RIFF/WAVE"),
            WavError::BadHeader(m) => write!(f, "cabecera WAV no válida: {m}"),
            WavError::Truncated => write!(f, "WAV truncado"),
            WavError::Unsupported(m) => write!(f, "WAV no soportado: {m}"),
        }
    }
}

impl std::error::Error for WavError {}

const FORMAT_PCM: u16 = 1;
const FORMAT_EXTENSIBLE: u16 = 0xFFFE;

fn u16_at(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn u32_at(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

/// Decodifica un WAV completo en memoria.
pub fn decode(data: &[u8]) -> Result<Pcm> {
    if data.len() < 12 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(WavError::BadMagic);
    }
    let riff_end = 8u64 + u64::from(u32_at(data, 4));
    // Un tamaño RIFF menor que la propia cabecera (12 bytes) no es un WAV.
    if riff_end < 12 {
        return Err(WavError::BadHeader("tamaño RIFF menor que la cabecera"));
    }
    if riff_end > data.len() as u64 {
        return Err(WavError::Truncated);
    }
    let body = &data[12..riff_end as usize];

    let mut fmt: Option<(u32, u8, u8)> = None; // (sample_rate, channels, bits)
    let mut pcm_bytes: Option<&[u8]> = None;
    let mut pos = 0usize;

    while pos < body.len() {
        if body.len() - pos < 8 {
            return Err(WavError::Truncated);
        }
        let id = &body[pos..pos + 4];
        let size = u32_at(body, pos + 4) as usize;
        let start = pos + 8;
        let end = start.checked_add(size).ok_or(WavError::Truncated)?;
        if end > body.len() {
            return Err(WavError::Truncated);
        }
        let chunk = &body[start..end];

        match id {
            b"fmt " => {
                if fmt.is_some() {
                    return Err(WavError::BadHeader("dos bloques fmt"));
                }
                fmt = Some(parse_fmt(chunk)?);
            }
            b"data" => {
                if pcm_bytes.is_some() {
                    return Err(WavError::BadHeader("dos bloques data"));
                }
                pcm_bytes = Some(chunk);
            }
            _ => {} // bloques desconocidos (LIST, fact, ...) se saltan
        }

        // Los bloques van alineados a 2 bytes; el relleno cuenta.
        pos = end + (size & 1);
    }

    let (sample_rate, channels, bits) = fmt.ok_or(WavError::BadHeader("falta fmt"))?;
    let pcm = pcm_bytes.ok_or(WavError::BadHeader("falta data"))?;

    let bytes_per_sample = usize::from(bits / 8);
    let frame = bytes_per_sample * usize::from(channels);
    if pcm.len() % frame != 0 {
        return Err(WavError::Truncated);
    }

    let mut samples = Vec::with_capacity(pcm.len() / bytes_per_sample);
    for s in pcm.chunks_exact(bytes_per_sample) {
        samples.push(match bits {
            8 => i32::from(s[0]) - 128,
            16 => i32::from(i16::from_le_bytes([s[0], s[1]])),
            24 => (i32::from(s[2] as i8) << 16) | (i32::from(s[1]) << 8) | i32::from(s[0]),
            _ => i32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        });
    }

    Ok(Pcm { sample_rate, channels, bits, samples })
}

/// Valida el bloque `fmt ` y devuelve (frecuencia, canales, bits por muestra).
fn parse_fmt(c: &[u8]) -> Result<(u32, u8, u8)> {
    if c.len() < 16 {
        return Err(WavError::BadHeader("fmt demasiado corto"));
    }
    let mut format = u16_at(c, 0);
    if format == FORMAT_EXTENSIBLE {
        // WAVE_FORMAT_EXTENSIBLE: el formato real son los 2 primeros bytes del
        // SubFormat GUID, que empieza en el byte 24 del bloque.
        if c.len() < 26 {
            return Err(WavError::BadHeader("fmt extensible demasiado corto"));
        }
        format = u16_at(c, 24);
    }
    if format != FORMAT_PCM {
        return Err(WavError::Unsupported("solo PCM entero"));
    }

    let channels = u16_at(c, 2);
    let sample_rate = u32_at(c, 4);
    let block_align = u16_at(c, 12);
    let bits = u16_at(c, 14);

    if !(1..=8).contains(&channels) {
        return Err(WavError::Unsupported("canales fuera de 1..=8"));
    }
    if sample_rate == 0 {
        return Err(WavError::BadHeader("frecuencia cero"));
    }
    if !matches!(bits, 8 | 16 | 24 | 32) {
        return Err(WavError::Unsupported("profundidad distinta de 8, 16, 24 o 32"));
    }
    if block_align != channels * (bits / 8) {
        return Err(WavError::BadHeader("block_align no coincide"));
    }
    Ok((sample_rate, channels as u8, bits as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construye un WAV PCM mínimo.
    fn build(channels: u16, bits: u16, sample_rate: u32, data: &[u8]) -> Vec<u8> {
        let block_align = channels * (bits / 8);
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&((4 + 8 + 16 + 8 + data.len()) as u32).to_le_bytes());
        v.extend_from_slice(b"WAVE");
        v.extend_from_slice(b"fmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&FORMAT_PCM.to_le_bytes());
        v.extend_from_slice(&channels.to_le_bytes());
        v.extend_from_slice(&sample_rate.to_le_bytes());
        v.extend_from_slice(&(sample_rate * u32::from(block_align)).to_le_bytes());
        v.extend_from_slice(&block_align.to_le_bytes());
        v.extend_from_slice(&bits.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&(data.len() as u32).to_le_bytes());
        v.extend_from_slice(data);
        v
    }

    #[test]
    fn decodes_16_bit_stereo() {
        let data = [0x01, 0x00, 0xFF, 0xFF, 0x00, 0x80, 0xFF, 0x7F];
        let p = decode(&build(2, 16, 44100, &data)).unwrap();
        assert_eq!((p.sample_rate, p.channels, p.bits), (44100, 2, 16));
        assert_eq!(p.samples, vec![1, -1, -32768, 32767]);
    }

    #[test]
    fn decodes_24_bit_with_sign() {
        let data = [0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x80];
        let p = decode(&build(1, 24, 48000, &data)).unwrap();
        assert_eq!(p.samples, vec![-1, -8_388_608]);
    }

    #[test]
    fn eight_bit_is_centered_on_zero() {
        let p = decode(&build(1, 8, 8000, &[0, 128, 255])).unwrap();
        assert_eq!(p.samples, vec![-128, 0, 127]);
    }

    #[test]
    fn refuses_float_and_odd_depths() {
        let mut w = build(1, 16, 44100, &[0, 0]);
        w[20] = 3; // formato float
        assert!(matches!(decode(&w), Err(WavError::Unsupported(_))));
        let w = build(1, 12, 44100, &[0, 0]);
        assert!(matches!(decode(&w), Err(WavError::Unsupported(_))));
    }

    #[test]
    fn refuses_bad_magic_and_missing_blocks() {
        assert_eq!(decode(b"RIFX\0\0\0\0WAVE"), Err(WavError::BadMagic));
        assert_eq!(decode(&[]), Err(WavError::BadMagic));
    }

    #[test]
    fn refuses_data_not_multiple_of_frame() {
        let w = build(2, 16, 44100, &[0, 0, 0]);
        assert_eq!(decode(&w), Err(WavError::Truncated));
    }

    /// Ningún prefijo del fichero válido debe causar pánico ni dar audio
    /// parcial: o es error, o es el fichero completo.
    #[test]
    fn every_truncation_is_an_error() {
        let w = build(2, 16, 44100, &[1, 2, 3, 4, 5, 6, 7, 8]);
        for n in 0..w.len() {
            assert!(decode(&w[..n]).is_err(), "prefijo de {n} bytes aceptado");
        }
        assert!(decode(&w).is_ok());
    }

    /// Bytes alterados: nunca pánico.
    #[test]
    fn byte_flips_never_panic() {
        let base = build(2, 24, 48000, &[9; 24]);
        for i in 0..base.len() {
            for x in [0x00u8, 0xFF, 0x80, 0x7F] {
                let mut w = base.clone();
                w[i] = x;
                let _ = decode(&w);
            }
        }
    }

    /// Referencia: ffmpeg escribió el WAV y el raw con el mismo códec; el lector
    /// debe producir exactamente las mismas muestras.
    fn reference(name: &str, bits: u8, bytes_per: usize) {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/wav/");
        let wav = std::fs::read(format!("{dir}ref_{name}.wav")).unwrap();
        let raw = std::fs::read(format!("{dir}ref_{name}.raw")).unwrap();
        let p = decode(&wav).unwrap();
        assert_eq!((p.sample_rate, p.channels, p.bits), (48000, 2, bits));
        let expected: Vec<i32> = raw
            .chunks_exact(bytes_per)
            .map(|s| match bits {
                8 => i32::from(s[0]) - 128,
                16 => i32::from(i16::from_le_bytes([s[0], s[1]])),
                24 => (i32::from(s[2] as i8) << 16) | (i32::from(s[1]) << 8) | i32::from(s[0]),
                _ => i32::from_le_bytes([s[0], s[1], s[2], s[3]]),
            })
            .collect();
        assert_eq!(p.samples, expected);
    }

    #[test]
    fn matches_ffmpeg_u8() { reference("u8", 8, 1); }
    #[test]
    fn matches_ffmpeg_s16() { reference("s16", 16, 2); }
    #[test]
    fn matches_ffmpeg_s24() { reference("s24", 24, 3); }
    #[test]
    fn matches_ffmpeg_s32() { reference("s32", 32, 4); }
}
