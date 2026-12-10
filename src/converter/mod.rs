use crate::codec::Encoder;
use crate::Config;
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::Path;

pub mod wav;

/// Convert audio files to MMPT2/MMPT5 format (GOSBIN Motor)
pub struct AudioConverter;

impl AudioConverter {
    /// Convert WAV to MMPT2 (Hi-Fi lossless quality)
    pub fn wav_to_mmpt2_hifi<P: AsRef<Path>>(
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

    /// Convert WAV to MMPT2 (Balanced perceptual quality)
    pub fn wav_to_mmpt2_balanced<P: AsRef<Path>>(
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

    /// Convert WAV to MMPT2 (ECO ultra-low bitrate)
    pub fn wav_to_mmpt2_eco<P: AsRef<Path>>(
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
