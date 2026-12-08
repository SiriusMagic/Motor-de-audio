//! `.mpt4` file container: header + length-prefixed blocks of planar-encoded audio.
//!
//! Layout (little-endian):
//! ```text
//! header (16 bytes): "MPT4" | version u8 = 5 | quality u8 | channels u8 | reserved u8
//!                    | sample_rate u32 | reserved u32
//! block*:            payload_len u32 | payload
//! payload:           for each channel: len u32 | codec bitstream of that channel's samples
//! ```
//! EcoBattery files are always mono (input is downmixed).

use crate::{Config, Decoder, Encoder, Quality};

/// Size in bytes of the file header.
pub const HEADER_LEN: usize = 16;
const MAGIC: &[u8; 4] = b"MPT4";
const VERSION: u8 = 5;

/// Parsed `.mpt4` file header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mpt4Header {
    /// Quality category the file was encoded with.
    pub quality: Quality,
    /// Channels stored in the file.
    pub channels: u8,
    /// Sample rate in Hz.
    pub sample_rate: u32,
}

/// Quality from its on-disk id (0 Cinema, 1 Balanced, 2 EcoBattery).
pub fn quality_from_id(id: u8) -> Option<Quality> {
    match id {
        0 => Some(Quality::Cinema),
        1 => Some(Quality::Balanced),
        2 => Some(Quality::EcoBattery),
        _ => None,
    }
}

fn quality_id(q: Quality) -> u8 {
    match q {
        Quality::Cinema => 0,
        Quality::Balanced => 1,
        Quality::EcoBattery => 2,
    }
}

/// Channels a file stores for a given input channel count and quality.
pub fn stored_channels(input_channels: u8, quality: Quality) -> u8 {
    if quality == Quality::EcoBattery { 1 } else { input_channels }
}

/// Build the header for a new file.
pub fn write_header(sample_rate: u32, input_channels: u8, quality: Quality) -> Vec<u8> {
    let mut h = Vec::with_capacity(HEADER_LEN);
    h.extend_from_slice(MAGIC);
    h.push(VERSION);
    h.push(quality_id(quality));
    h.push(stored_channels(input_channels, quality));
    h.push(0);
    h.extend_from_slice(&sample_rate.to_le_bytes());
    h.extend_from_slice(&0u32.to_le_bytes());
    h
}

/// Parse a file header.
pub fn read_header(bytes: &[u8]) -> Option<Mpt4Header> {
    if bytes.len() < HEADER_LEN || &bytes[0..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let channels = bytes[6];
    if channels == 0 {
        return None;
    }
    Some(Mpt4Header {
        quality: quality_from_id(bytes[5])?,
        channels,
        sample_rate: u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]),
    })
}

fn codec_config(quality: Quality, channels: u8) -> Config {
    Config { quality, channels, ..Config::default() }
}

/// Encode one block of interleaved 16-bit PCM into a block payload (without the length prefix).
pub fn encode_block(pcm: &[i16], input_channels: u8, quality: Quality) -> Vec<u8> {
    let in_ch = input_channels.max(1) as usize;
    let frames = pcm.len() / in_ch;

    let planes: Vec<Vec<f32>> = if quality == Quality::EcoBattery {
        let mono = (0..frames)
            .map(|f| {
                let sum: i32 = pcm[f * in_ch..f * in_ch + in_ch].iter().map(|&s| s as i32).sum();
                (sum / in_ch as i32) as f32 / 32768.0
            })
            .collect();
        vec![mono]
    } else {
        (0..in_ch)
            .map(|c| (0..frames).map(|f| pcm[f * in_ch + c] as f32 / 32768.0).collect())
            .collect()
    };

    let mut out = Vec::new();
    for plane in &planes {
        let mut encoder = Encoder::new(codec_config(quality, planes.len() as u8));
        let bits = encoder.encode(plane);
        out.extend_from_slice(&(bits.len() as u32).to_le_bytes());
        out.extend_from_slice(&bits);
    }
    out
}

/// Decode one block payload into interleaved 16-bit PCM with `channels` channels.
pub fn decode_block(payload: &[u8], channels: u8) -> Vec<i16> {
    let ch = channels.max(1) as usize;
    let mut planes: Vec<Vec<f32>> = Vec::with_capacity(ch);
    let mut pos = 0;
    for _ in 0..ch {
        if pos + 4 > payload.len() {
            return Vec::new();
        }
        let len = u32::from_le_bytes([payload[pos], payload[pos + 1], payload[pos + 2], payload[pos + 3]]) as usize;
        pos += 4;
        if pos + len > payload.len() {
            return Vec::new();
        }
        let bits = &payload[pos..pos + len];
        pos += len;

        let expected = if bits.len() >= 8 {
            u32::from_le_bytes([bits[4], bits[5], bits[6], bits[7]]) as usize
        } else {
            0
        };
        let mut decoder = Decoder::new(Config::default());
        let mut plane = decoder.decode(bits);
        plane.resize(expected, plane.last().copied().unwrap_or(0.0));
        planes.push(plane);
    }

    let frames = planes.iter().map(|p| p.len()).min().unwrap_or(0);
    let mut out = Vec::with_capacity(frames * ch);
    for f in 0..frames {
        for plane in &planes {
            out.push((plane[f] * 32768.0).round().clamp(-32768.0, 32767.0) as i16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stereo_tone(frames: usize) -> Vec<i16> {
        (0..frames)
            .flat_map(|i| {
                let t = i as f32 / 44100.0;
                let l = (t * 440.0 * std::f32::consts::TAU).sin() * 12000.0;
                let r = (t * 660.0 * std::f32::consts::TAU).sin() * 8000.0;
                [l as i16, r as i16]
            })
            .collect()
    }

    #[test]
    fn header_roundtrip() {
        let h = write_header(44100, 2, Quality::Balanced);
        assert_eq!(h.len(), HEADER_LEN);
        let parsed = read_header(&h).unwrap();
        assert_eq!(parsed, Mpt4Header { quality: Quality::Balanced, channels: 2, sample_rate: 44100 });
        assert_eq!(read_header(&write_header(48000, 2, Quality::EcoBattery)).unwrap().channels, 1);
        assert!(read_header(b"NOPE............").is_none());
    }

    #[test]
    fn cinema_block_is_lossless() {
        let pcm = stereo_tone(44100);
        let payload = encode_block(&pcm, 2, Quality::Cinema);
        assert!(payload.len() < pcm.len() * 2, "should compress");
        assert_eq!(decode_block(&payload, 2), pcm);
    }

    #[test]
    fn balanced_block_is_close() {
        let pcm = stereo_tone(44100);
        let out = decode_block(&encode_block(&pcm, 2, Quality::Balanced), 2);
        assert_eq!(out.len(), pcm.len());
        let max_err = pcm.iter().zip(&out).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
        assert!(max_err < 64, "max error {max_err}");
    }

    #[test]
    fn eco_block_is_mono_and_full_length() {
        let pcm = stereo_tone(44101);
        let out = decode_block(&encode_block(&pcm, 2, Quality::EcoBattery), 1);
        assert_eq!(out.len(), 44101);
    }
}
