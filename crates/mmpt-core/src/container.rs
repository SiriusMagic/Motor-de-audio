//! Contenedor MMPT v1: un solo formato, con pistas de audio y vídeo.
//!
//! Lo usan Stone, Stone Video, Grabadora y Archivos. Un solo lector sirve para todos.
//! Especificación completa en `FUTURO.md` (sección «Contenedor MMPT v1»).
//!
//! Diseño: el índice va al final del archivo (como en MP4), así que escribir es secuencial
//! y leer localiza cada pista con un salto. Todos los desplazamientos y longitudes se
//! comprueban antes de usarlos: un archivo corrupto devuelve error, nunca `panic`.
//!
//! Sin dependencias externas.

use crate::gosbi::{self, GsbError, Pcm};

/// Firma del contenedor.
pub const MAGIC: &[u8; 4] = b"MMPT";
/// Versión de este contenedor.
pub const VERSION: u8 = 1;
/// Longitud de la cabecera (bytes).
pub const HEADER_LEN: usize = 16;
/// Longitud de cada entrada del índice (bytes).
pub const TRACK_LEN: usize = 24;

/// Tipo de pista.
pub const KIND_AUDIO: u8 = 1;
pub const KIND_VIDEO: u8 = 2;

/// Códec de pista. Los identificadores no asignados se reservan; un lector antiguo
/// los lista pero no los decodifica.
pub const CODEC_GSBI: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerError {
    /// La firma no es `MMPT`.
    BadMagic,
    /// Versión de contenedor que este lector no conoce.
    UnsupportedVersion(u8),
    /// Los datos terminan antes de lo que indica la cabecera o el índice.
    Truncated,
    /// Un desplazamiento, longitud o campo no cuadra con el archivo.
    BadIndex(&'static str),
    /// Pista válida, pero el códec no se puede decodificar aquí.
    UnsupportedCodec(u8),
    /// Pista que no es del tipo pedido (por ejemplo, decodificar audio de un vídeo).
    WrongKind,
    /// El códec de audio reporta un error interno.
    Audio(GsbError),
    /// Demasiadas pistas para escribir (el índice cabe en 16 bits).
    TooManyTracks,
}

impl std::fmt::Display for ContainerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ContainerError::BadMagic => write!(f, "no es un archivo MMPT"),
            ContainerError::UnsupportedVersion(v) => write!(f, "versión de contenedor {v} no soportada"),
            ContainerError::Truncated => write!(f, "archivo truncado"),
            ContainerError::BadIndex(m) => write!(f, "índice inválido: {m}"),
            ContainerError::UnsupportedCodec(c) => write!(f, "códec {c} no soportado"),
            ContainerError::WrongKind => write!(f, "la pista no es del tipo pedido"),
            ContainerError::Audio(e) => write!(f, "audio: {e:?}"),
            ContainerError::TooManyTracks => write!(f, "demasiadas pistas"),
        }
    }
}

impl std::error::Error for ContainerError {}

pub type Result<T> = std::result::Result<T, ContainerError>;

/// Pista que se escribe en un contenedor nuevo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub kind: u8,
    pub codec: u8,
    pub sample_rate: u32,
    pub channels: u8,
    pub bits: u8,
    /// Carga del códec (para GSBI, el flujo completo con su propia cabecera).
    pub payload: Vec<u8>,
}

/// Entrada del índice al leer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub kind: u8,
    pub codec: u8,
    pub sample_rate: u32,
    pub channels: u8,
    pub bits: u8,
    offset: usize,
    len: usize,
}

/// Escribe un contenedor MMPT v1 con las pistas dadas.
///
/// Disposición: cabecera, datos de las pistas en orden, índice al final.
pub fn write(tracks: &[Track]) -> Result<Vec<u8>> {
    if tracks.len() > u16::MAX as usize {
        return Err(ContainerError::TooManyTracks);
    }
    let mut out = Vec::with_capacity(HEADER_LEN + tracks.iter().map(|t| t.payload.len()).sum::<usize>());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.push(0); // reservado
    out.extend_from_slice(&(tracks.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u64.to_le_bytes()); // índice: se rellena al final

    let mut offsets = Vec::with_capacity(tracks.len());
    for t in tracks {
        offsets.push(out.len());
        out.extend_from_slice(&t.payload);
    }

    let index_offset = out.len();
    for (t, &offset) in tracks.iter().zip(&offsets) {
        out.push(t.kind);
        out.push(t.codec);
        out.push(t.channels);
        out.push(t.bits);
        out.extend_from_slice(&t.sample_rate.to_le_bytes());
        out.extend_from_slice(&(offset as u64).to_le_bytes());
        out.extend_from_slice(&(t.payload.len() as u64).to_le_bytes());
    }
    out[8..16].copy_from_slice(&(index_offset as u64).to_le_bytes());
    Ok(out)
}

/// Lector de un contenedor MMPT v1 en memoria.
#[derive(Debug)]
pub struct Container<'a> {
    data: &'a [u8],
    tracks: Vec<Entry>,
}

impl<'a> Container<'a> {
    /// Abre un contenedor y valida su cabecera e índice. No decodifica nada todavía.
    pub fn open(data: &'a [u8]) -> Result<Self> {
        if data.len() < HEADER_LEN {
            return Err(ContainerError::Truncated);
        }
        if &data[..4] != MAGIC {
            return Err(ContainerError::BadMagic);
        }
        let version = data[4];
        if version != VERSION {
            return Err(ContainerError::UnsupportedVersion(version));
        }
        let count = u16::from_le_bytes([data[6], data[7]]) as usize;
        let index_offset = read_u64(data, 8)?;
        let index_len = count
            .checked_mul(TRACK_LEN)
            .ok_or(ContainerError::BadIndex("índice demasiado grande"))?;
        let index_end = index_offset
            .checked_add(index_len)
            .ok_or(ContainerError::BadIndex("índice fuera de rango"))?;
        if index_offset < HEADER_LEN || index_end > data.len() {
            return Err(ContainerError::BadIndex("índice fuera del archivo"));
        }

        let mut tracks = Vec::with_capacity(count);
        for i in 0..count {
            let at = index_offset + i * TRACK_LEN;
            let kind = data[at];
            let codec = data[at + 1];
            let channels = data[at + 2];
            let bits = data[at + 3];
            let sample_rate = u32::from_le_bytes([data[at + 4], data[at + 5], data[at + 6], data[at + 7]]);
            let offset = read_u64(data, at + 8)?;
            let len = read_u64(data, at + 16)?;
            let end = offset
                .checked_add(len)
                .ok_or(ContainerError::BadIndex("pista fuera de rango"))?;
            // Los datos de las pistas van entre la cabecera y el índice.
            if offset < HEADER_LEN || end > index_offset {
                return Err(ContainerError::BadIndex("datos de pista fuera de su zona"));
            }
            tracks.push(Entry { kind, codec, sample_rate, channels, bits, offset, len });
        }
        Ok(Self { data, tracks })
    }

    /// Pistas del contenedor, en orden.
    pub fn tracks(&self) -> &[Entry] {
        &self.tracks
    }

    /// Carga cruda de una pista (sin decodificar).
    pub fn payload(&self, index: usize) -> Result<&'a [u8]> {
        let e = self.tracks.get(index).ok_or(ContainerError::BadIndex("pista inexistente"))?;
        Ok(&self.data[e.offset..e.offset + e.len])
    }

    /// Decodifica una pista de audio a PCM. Hoy solo soporta GSBI.
    pub fn decode_audio(&self, index: usize) -> Result<Pcm> {
        let e = *self.tracks.get(index).ok_or(ContainerError::BadIndex("pista inexistente"))?;
        if e.kind != KIND_AUDIO {
            return Err(ContainerError::WrongKind);
        }
        match e.codec {
            CODEC_GSBI => gosbi::decode(self.payload(index)?).map_err(ContainerError::Audio),
            other => Err(ContainerError::UnsupportedCodec(other)),
        }
    }
}

fn read_u64(data: &[u8], at: usize) -> Result<usize> {
    let bytes = data.get(at..at + 8).ok_or(ContainerError::Truncated)?;
    let mut b = [0u8; 8];
    b.copy_from_slice(bytes);
    usize::try_from(u64::from_le_bytes(b)).map_err(|_| ContainerError::BadIndex("desplazamiento no representable"))
}

/// Pista de audio GSBI lista para escribir.
pub fn audio_track(pcm: &Pcm) -> std::result::Result<Track, GsbError> {
    Ok(Track {
        kind: KIND_AUDIO,
        codec: CODEC_GSBI,
        sample_rate: pcm.sample_rate,
        channels: pcm.channels,
        bits: pcm.bits,
        payload: gosbi::encode(pcm)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo_pcm() -> Pcm {
        let frames = 4800usize;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let t = i as f32 / 48_000.0;
            let l = (t * 440.0 * std::f32::consts::TAU).sin() * 12_000.0;
            let r = (t * 660.0 * std::f32::consts::TAU).sin() * 9_000.0;
            samples.push(l.round() as i32);
            samples.push(r.round() as i32);
        }
        Pcm { sample_rate: 48_000, channels: 2, bits: 16, samples }
    }

    #[test]
    fn audio_round_trips_exactly_through_the_container() {
        let pcm = stereo_pcm();
        let bytes = write(&[audio_track(&pcm).unwrap()]).unwrap();
        let c = Container::open(&bytes).unwrap();
        assert_eq!(c.tracks().len(), 1);
        assert_eq!(c.tracks()[0].kind, KIND_AUDIO);
        assert_eq!(c.tracks()[0].sample_rate, 48_000);
        assert_eq!(c.decode_audio(0).unwrap(), pcm);
    }

    #[test]
    fn several_tracks_keep_their_order_and_payloads() {
        let a = audio_track(&stereo_pcm()).unwrap();
        let v = Track { kind: KIND_VIDEO, codec: 16, sample_rate: 0, channels: 0, bits: 0, payload: vec![1, 2, 3] };
        let bytes = write(&[a.clone(), v.clone()]).unwrap();
        let c = Container::open(&bytes).unwrap();
        assert_eq!(c.tracks().len(), 2);
        assert_eq!(c.payload(0).unwrap(), a.payload.as_slice());
        assert_eq!(c.payload(1).unwrap(), v.payload.as_slice());
    }

    #[test]
    fn unknown_codec_is_listed_but_not_decoded() {
        let v = Track { kind: KIND_AUDIO, codec: 99, sample_rate: 48_000, channels: 2, bits: 16, payload: vec![0; 8] };
        let bytes = write(&[v]).unwrap();
        let c = Container::open(&bytes).unwrap();
        assert_eq!(c.tracks()[0].codec, 99);
        assert_eq!(c.decode_audio(0).unwrap_err(), ContainerError::UnsupportedCodec(99));
    }

    #[test]
    fn decoding_a_video_track_as_audio_is_refused() {
        let v = Track { kind: KIND_VIDEO, codec: CODEC_GSBI, sample_rate: 0, channels: 0, bits: 0, payload: vec![0; 4] };
        let bytes = write(&[v]).unwrap();
        let c = Container::open(&bytes).unwrap();
        assert_eq!(c.decode_audio(0).unwrap_err(), ContainerError::WrongKind);
    }

    #[test]
    fn empty_container_is_valid() {
        let bytes = write(&[]).unwrap();
        let c = Container::open(&bytes).unwrap();
        assert!(c.tracks().is_empty());
        assert_eq!(c.decode_audio(0).unwrap_err(), ContainerError::BadIndex("pista inexistente"));
    }

    #[test]
    fn rejects_bad_magic_and_unknown_versions() {
        let mut bytes = write(&[]).unwrap();
        bytes[0] = b'X';
        assert_eq!(Container::open(&bytes).unwrap_err(), ContainerError::BadMagic);
        let mut bytes = write(&[]).unwrap();
        bytes[4] = 9;
        assert_eq!(Container::open(&bytes).unwrap_err(), ContainerError::UnsupportedVersion(9));
    }

    #[test]
    fn rejects_truncated_files_without_panicking() {
        let bytes = write(&[audio_track(&stereo_pcm()).unwrap()]).unwrap();
        for cut in 0..bytes.len() {
            let r = Container::open(&bytes[..cut]);
            if let Ok(c) = r {
                // Si abre, decodificar debe dar error o PCM, nunca pánico.
                let _ = c.decode_audio(0);
            }
        }
        assert!(Container::open(&bytes[..HEADER_LEN - 1]).is_err());
    }

    #[test]
    fn rejects_offsets_that_point_outside_the_file() {
        let mut bytes = write(&[Track {
            kind: KIND_AUDIO, codec: CODEC_GSBI, sample_rate: 1, channels: 1, bits: 16, payload: vec![0; 16],
        }]).unwrap();
        // Desplazamiento de datos de la pista (en el índice, campo offset) hacia el infinito.
        let index_offset = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) as usize;
        bytes[index_offset + 8..index_offset + 16].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(matches!(Container::open(&bytes), Err(ContainerError::BadIndex(_))));
    }

    #[test]
    fn byte_flips_never_panic() {
        // Robustez determinista: cada alteración da Ok o Err, nunca pánico.
        let bytes = write(&[audio_track(&stereo_pcm()).unwrap()]).unwrap();
        let mut seed = 0x1234_5678_9ABC_DEF0u64;
        for _ in 0..3000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let pos = (seed >> 33) as usize % bytes.len();
            let mask = ((seed >> 20) as u8) | 1;
            let mut d = bytes.clone();
            d[pos] ^= mask;
            if let Ok(c) = Container::open(&d) {
                let _ = c.decode_audio(0);
            }
        }
    }
}
