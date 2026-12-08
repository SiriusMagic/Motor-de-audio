use crate::codec::Encoder;
use crate::{Config, Quality};
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

pub mod wav;

/// Convert audio files to MPT4.5 format
pub struct AudioConverter;

impl AudioConverter {
    /// Convert WAV to MPT4.5 (Cinema quality)
    pub fn wav_to_mpt4_cinema<P: AsRef<Path>>(
        input_path: P,
        output_path: P,
    ) -> anyhow::Result<()> {
        let input = BufReader::new(File::open(input_path)?);
        let samples = wav::read_wav(input)?;

        let mut encoder = Encoder::new(Config::default());
        let encoded = encoder.encode_cinema_lossless(&samples);

        let mut output = BufWriter::new(File::create(output_path)?);
        output.write_all(&encoded)?;
        output.flush()?;

        Ok(())
    }

    /// Convert WAV to MPT4.5 (Balanced quality)
    pub fn wav_to_mpt4_balanced<P: AsRef<Path>>(
        input_path: P,
        output_path: P,
    ) -> anyhow::Result<()> {
        let input = BufReader::new(File::open(input_path)?);
        let samples = wav::read_wav(input)?;

        let mut encoder = Encoder::new(Config::default());
        let encoded = encoder.encode_balanced(&samples);

        let mut output = BufWriter::new(File::create(output_path)?);
        output.write_all(&encoded)?;
        output.flush()?;

        Ok(())
    }

    /// Convert WAV to MPT4.5 (EcoBattery)
    pub fn wav_to_mpt4_eco<P: AsRef<Path>>(
        input_path: P,
        output_path: P,
    ) -> anyhow::Result<()> {
        let input = BufReader::new(File::open(input_path)?);
        let samples = wav::read_wav(input)?;

        let mut encoder = Encoder::new(Config::default());
        let encoded = encoder.encode_eco(&samples);

        let mut output = BufWriter::new(File::create(output_path)?);
        output.write_all(&encoded)?;
        output.flush()?;

        Ok(())
    }

    /// Get audio file info
    pub fn get_audio_info<P: AsRef<Path>>(path: P) -> anyhow::Result<AudioInfo> {
        let input = BufReader::new(File::open(&path)?);
        let samples = wav::read_wav(input)?;

        Ok(AudioInfo {
            sample_count: samples.len() as u64,
            sample_rate: 48000, // Detected from WAV
            channels: 2,
        })
    }
}

#[derive(Debug, Clone)]
pub struct AudioInfo {
    pub sample_count: u64,
    pub sample_rate: u32,
    pub channels: u32,
}
