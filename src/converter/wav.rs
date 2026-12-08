use hound::WavReader;
use std::io::Read;

/// Read WAV file and extract audio samples
pub fn read_wav<R: Read>(reader: R) -> anyhow::Result<Vec<f32>> {
    let wav_reader = WavReader::new(reader)?;
    let spec = wav_reader.spec();

    let mut samples = Vec::new();

    match spec.sample_format {
        hound::SampleFormat::Float => {
            for sample in wav_reader.into_samples::<f32>() {
                samples.push(sample?);
            }
        }
        hound::SampleFormat::Int => {
            for sample in wav_reader.into_samples::<i32>() {
                let s = sample? as f32 / (1i32 << 31) as f32;
                samples.push(s);
            }
        }
    }

    Ok(samples)
}

/// Write audio samples to WAV file
pub fn write_wav<W: std::io::Write + std::io::Seek>(
    writer: W,
    samples: &[f32],
    sample_rate: u32,
    channels: u16,
) -> anyhow::Result<()> {
    let spec = hound::WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };

    let mut wav_writer = hound::WavWriter::new(writer, spec)?;

    for &sample in samples {
        wav_writer.write_sample(sample)?;
    }

    wav_writer.finalize()?;
    Ok(())
}
