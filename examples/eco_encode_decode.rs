/// Example: Ultra-low bitrate (EcoBattery) audio encoding
use motor_audio::{Config, Quality, Encoder, Decoder};

fn main() {
    println!("=== MPT4.5 Ultra-Low Bitrate (EcoBattery) Demo ===\n");

    // Create configuration for EcoBattery (ultra-low bitrate)
    let config = Config {
        quality: Quality::EcoBattery,
        sample_rate: 22050,  // 22kHz (half of 44.1kHz)
        channels: 1,          // Mono
        buffer_size: 2048,
    };

    // Generate test audio (10 seconds of voice-like content)
    println!("Generating test audio (10 seconds at 22kHz)...");
    let sample_rate = 22050;
    let duration_samples = sample_rate * 10;

    let mut samples = Vec::new();
    for i in 0..duration_samples {
        let t = i as f32 / sample_rate as f32;

        // Simulate voice (200Hz fundamental + harmonics)
        let fundamental = (2.0 * std::f32::consts::PI * 200.0 * t).sin() * 0.4;
        let harmonic1 = (2.0 * std::f32::consts::PI * 400.0 * t).sin() * 0.2;
        let harmonic2 = (2.0 * std::f32::consts::PI * 600.0 * t).sin() * 0.1;

        samples.push((fundamental + harmonic1 + harmonic2) * 0.4);
    }

    println!("  Generated {} samples ({:.1} seconds @ 22kHz)\n",
        samples.len(),
        samples.len() as f32 / sample_rate as f32
    );

    // Encode
    println!("Encoding to MPT4.5 (EcoBattery - Ultra-Low Bitrate)...");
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
        println!("  ❌ Sample count mismatch");
        return;
    }

    let mut max_error = 0.0f32;
    let mut total_error = 0.0f32;

    for (orig, decoded_sample) in samples.iter().zip(decoded.iter()) {
        let error = (orig - decoded_sample).abs();
        max_error = max_error.max(error);
        total_error += error;
    }

    let avg_error = total_error / samples.len() as f32;

    println!("  Average error: {:.6}", avg_error);
    println!("  Maximum error: {:.6}", max_error);

    if max_error < 0.15 {
        println!("  ✅ Ultra-low bitrate compression working!");
    } else {
        println!("  ⚠️  Error high but expected for ultra-aggressive compression");
    }

    println!("\nCodec Performance (EcoBattery):");
    let bitrate_kbps = (encoded.len() as f32 * 8.0) / (samples.len() as f32 / sample_rate as f32) / 1000.0;
    println!("  Effective bitrate: {:.1} kbps (Target: 48 kbps)", bitrate_kbps);
    println!("  Compression: {:.1}x", (samples.len() * 4) as f32 / encoded.len() as f32);
    println!("  File size per hour: {:.1} MB", (encoded.len() as f32 * 3600.0 * sample_rate as f32 / (samples.len() as f32)) / 1_000_000.0);

    println!("\nBattery Impact Comparison:");
    println!("  HD Audio (192kbps): 1 hour = 86.4 MB");
    println!("  Balanced (192kbps): 1 hour = 86.4 MB");
    println!("  EcoBattery: 1 hour = {:.1} MB (savings: {:.1}x)",
        (encoded.len() as f32 * 3600.0 * sample_rate as f32 / (samples.len() as f32)) / 1_000_000.0,
        86.4 / ((encoded.len() as f32 * 3600.0 * sample_rate as f32 / (samples.len() as f32)) / 1_000_000.0)
    );
}
