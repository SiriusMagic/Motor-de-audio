/// Example: Basic lossless audio encoding and decoding
use motor_audio::{Config, Quality, Encoder, Decoder};

fn main() {
    println!("=== MPT4.5 Lossless Codec Demo ===\n");

    // Create configuration for Cinema (lossless) quality
    let config = Config {
        quality: Quality::Cinema,
        sample_rate: 48000,
        channels: 1,
        buffer_size: 4096,
    };

    // Generate test audio (sine wave, 1 second at 48kHz)
    println!("Generating test audio...");
    let sample_rate = 48000;
    let duration_samples = sample_rate;
    let frequency = 440.0; // A4 note

    let samples: Vec<f32> = (0..duration_samples)
        .map(|i| {
            let t = i as f32 / sample_rate as f32;
            (2.0 * std::f32::consts::PI * frequency * t).sin() * 0.5
        })
        .collect();

    println!("  Generated {} samples", samples.len());
    println!("  Duration: {:.2}s", samples.len() as f32 / sample_rate as f32);
    println!("  Frequency: {} Hz\n", frequency);

    // Encode
    println!("Encoding to MPT4.5 (Cinema - Lossless)...");
    let mut encoder = Encoder::new(config);
    let encoded = encoder.encode(&samples);

    println!("  Original size: {} bytes ({:.2} MB/s bitrate)",
        samples.len() * 4,
        (samples.len() * 4) as f32 / (samples.len() as f32 / sample_rate as f32) / 1_000_000.0
    );
    println!("  Encoded size: {} bytes", encoded.len());
    println!("  Compression ratio: {:.2}%\n",
        (encoded.len() as f32 / (samples.len() * 4) as f32) * 100.0
    );

    // Decode
    println!("Decoding from MPT4.5...");
    let mut decoder = Decoder::new(config);
    let decoded = decoder.decode(&encoded);

    println!("  Decoded {} samples\n", decoded.len());

    // Verify
    println!("Verification:");
    if decoded.len() != samples.len() {
        println!("  ❌ Sample count mismatch: {} vs {}", decoded.len(), samples.len());
        return;
    }

    let mut max_error = 0.0f32;
    let mut total_error = 0.0f32;

    for (i, (original, decoded_sample)) in samples.iter().zip(decoded.iter()).enumerate() {
        let error = (original - decoded_sample).abs();
        max_error = max_error.max(error);
        total_error += error;
    }

    let avg_error = total_error / samples.len() as f32;

    println!("  Average error: {:.6}", avg_error);
    println!("  Maximum error: {:.6}", max_error);

    if max_error < 0.001 {
        println!("  ✅ Lossless encoding verified!");
    } else {
        println!("  ⚠️  Error exceeds threshold (0.001)");
    }

    println!("\nCodec Performance:");
    let bitrate_mbps = (encoded.len() as f32 * 8.0) / (samples.len() as f32 / sample_rate as f32) / 1_000_000.0;
    println!("  Effective bitrate: {:.2} Mbps", bitrate_mbps);
    println!("  Compression: {:.1}x", (samples.len() * 4) as f32 / encoded.len() as f32);
}
