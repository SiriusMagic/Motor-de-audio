use motor_audio::{Config, CompressionMode};

fn main() {
    println!("=== Motor de Audio - MMPT (Modular Multimedia Platform Technology) ===");
    println!("Professional audio codec for Android streaming and kit-based metadata\n");

    // MMPT2 configuration profiles
    let hifi_cfg = Config {
        compression_mode: CompressionMode::HiFi,
        sample_rate: 48000,
        channels: 2,
        bit_depth: 24,
        buffer_size: 8192,
    };

    let balanced_cfg = Config {
        compression_mode: CompressionMode::Balanced,
        sample_rate: 44100,
        channels: 2,
        bit_depth: 16,
        buffer_size: 4096,
    };

    let eco_cfg = Config {
        compression_mode: CompressionMode::EcoBattery,
        sample_rate: 22050,
        channels: 1,
        bit_depth: 16,
        buffer_size: 2048,
    };

    println!("MMPT2 Compression Modes:");
    println!("  Hi-Fi:           {} Hz, {} bit, {} buffer (lossless)",
        hifi_cfg.sample_rate, hifi_cfg.bit_depth, hifi_cfg.buffer_size);
    println!("  Balanceado:      {} Hz, {} bit, {} buffer (lossy perceptual)",
        balanced_cfg.sample_rate, balanced_cfg.bit_depth, balanced_cfg.buffer_size);
    println!("  Ahorro Batería:  {} Hz, {} bit, {} buffer (ultra-low bitrate)",
        eco_cfg.sample_rate, eco_cfg.bit_depth, eco_cfg.buffer_size);

    println!("\n✨ MMPT2 Features:");
    println!("  ✓ Kit-based modular metadata (cover, lyrics, metadata)");
    println!("  ✓ Ultra-fast local lyrics search (ms, not seconds)");
    println!("  ✓ Direct module access via file offsets");
    println!("  ✓ Support for MMPT5 (video) in next phases");

    println!("\n📦 Project Status:");
    println!("  Phase 1: MMPT2 (Audio) - IN PROGRESS");
    println!("  Phase 2: Lossy codecs (Balanced, ECO)");
    println!("  Phase 3: Local search engine");
    println!("  Phase 4: Streaming architecture");
    println!("  Phase 5: MMPT5 (Video)");

    println!("\nRun 'cargo build --release' to compile.");
}
