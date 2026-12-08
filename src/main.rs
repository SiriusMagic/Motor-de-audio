use motor_audio::{Config, Quality};

fn main() {
    println!("=== Motor de Audio MPT4.5 ===");
    println!("High-performance audio codec for Android streaming\n");

    // Example configurations
    let cinema_cfg = Config {
        quality: Quality::Cinema,
        sample_rate: 48000,
        channels: 2,
        buffer_size: 8192,
    };

    let balanced_cfg = Config {
        quality: Quality::Balanced,
        sample_rate: 44100,
        channels: 2,
        buffer_size: 4096,
    };

    let eco_cfg = Config {
        quality: Quality::EcoBattery,
        sample_rate: 22050,
        channels: 1,
        buffer_size: 2048,
    };

    println!("Configuration Profiles:");
    println!("  Cinema:      {} Hz, {} bit, {} buffer",
        cinema_cfg.sample_rate, cinema_cfg.channels * 16, cinema_cfg.buffer_size);
    println!("  Balanced:    {} Hz, {} bit, {} buffer",
        balanced_cfg.sample_rate, balanced_cfg.channels * 16, balanced_cfg.buffer_size);
    println!("  Eco-Battery: {} Hz, {} bit, {} buffer",
        eco_cfg.sample_rate, eco_cfg.channels * 16, eco_cfg.buffer_size);

    println!("\nProject initialized. Run cargo build --release to compile.");
}
