/// Example: Lossy (Balanced) audio encoding and decoding
use motor_audio::{Config, Quality, Encoder, Decoder};

fn main() {
    println!("=== MPT4.5 Lossy (Balanced) Codec Demo ===\n");

    // Create configuration for Balanced (lossy) quality
    let config = Config {
        quality: Quality::Balanced,
        sample_rate: 44100,
        channels: 1,
        buffer_size: 4096,
    };

    // Generate test audio (stereo-like mix)
    println!("Generating test audio (5 seconds)...");
    let sample_rate = 44100;
    let duration_samples = sample_rate * 5;

    let mut samples = Vec::new();
    for i in 0..duration_samples {
        let t = i as f32 / sample_rate as f32;

        // Mix of three sine waves
        let f1 = (2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.3;  // A4
        let f2 = (2.0 * std::f32::consts::PI * 880.0 * t).sin() * 0.2;  // A5
        let f3 = (2.0 * std::f32::consts::PI * 220.0 * t).sin() * 0.2;  // A3

        samples.push((f1 + f2 + f3) * 0.4);
    }

    println!("  Generated {} samples ({:.1} seconds)\n", samples.len(), duration_samples as f32 / sample_rate as f32);

    // Encode
    println!("Encoding to MPT4.5 (Balanced - Lossy)...");
    let mut encoder = Encoder::new(config);
    let encoded = encoder.encode(&samples);

    println!("  Original size: {} bytes ({:.2} MB/s)",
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
    let mut error_above_01 = 0;

    for (orig, decoded_sample) in samples.iter().zip(decoded.iter()) {
        let error = (orig - decoded_sample).abs();
        max_error = max_error.max(error);
        total_error += error;
        if error > 0.01 {
            error_above_01 += 1;
        }
    }

    let avg_error = total_error / samples.len() as f32;

    println!("  Average error: {:.6}", avg_error);
    println!("  Maximum error: {:.6}", max_error);
    println!("  Samples with error > 0.01: {} ({:.1}%)",
        error_above_01,
        (error_above_01 as f32 / samples.len() as f32) * 100.0
    );

    if max_error < 0.05 {
        println!("  ✅ Lossy compression quality acceptable!");
    } else {
        println!("  ⚠️  Error exceeds 0.05 (acceptable threshold for lossy)");
    }

    println!("\nCodec Performance:");
    let bitrate_mbps = (encoded.len() as f32 * 8.0) / (samples.len() as f32 / sample_rate as f32) / 1_000_000.0;
    println!("  Effective bitrate: {:.2} Mbps (Target: 0.192 Mbps)", bitrate_mbps);
    println!("  Compression: {:.1}x", (samples.len() * 4) as f32 / encoded.len() as f32);
    println!("  File size per hour: {:.1} MB", (encoded.len() as f32 * 3600.0 * sample_rate as f32 / (samples.len() as f32)) / 1_000_000.0);
}
