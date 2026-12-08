use motor_audio::converter::AudioConverter;
use std::io::{self, Write};
use std::path::PathBuf;
use walkdir::WalkDir;

fn main() {
    println!("\n╔════════════════════════════════════════╗");
    println!("║   Motor de Audio - Demo App v0.1.0    ║");
    println!("║        MPT4.5 Codec Converter         ║");
    println!("╚════════════════════════════════════════╝\n");

    loop {
        println!("\n┌─ MAIN MENU ────────────────────────────┐");
        println!("│ 1) Browse & Convert Audio Folder       │");
        println!("│ 2) Convert Single File                 │");
        println!("│ 3) About Motor de Audio                │");
        println!("│ 4) Exit                                │");
        println!("└────────────────────────────────────────┘");

        print!("\nSelect option: ");
        io::stdout().flush().unwrap();

        let mut choice = String::new();
        io::stdin().read_line(&mut choice).unwrap();

        match choice.trim() {
            "1" => browse_folder(),
            "2" => convert_single_file(),
            "3" => show_about(),
            "4" => {
                println!("\nGracías por usar Motor de Audio. ¡Hasta luego! 🎵\n");
                break;
            }
            _ => println!("❌ Invalid option. Please try again."),
        }
    }
}

fn browse_folder() {
    print!("\nEnter audio folder path: ");
    io::stdout().flush().unwrap();

    let mut path = String::new();
    io::stdin().read_line(&mut path).unwrap();
    let path = path.trim();

    if !std::path::Path::new(path).exists() {
        println!("❌ Folder not found: {}", path);
        return;
    }

    println!("\n📁 Scanning folder: {}", path);

    let mut audio_files = Vec::new();
    for entry in WalkDir::new(path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
    {
        let ext = entry.path().extension().and_then(|s| s.to_str());
        if matches!(ext, Some("wav") | Some("mp3") | Some("flac")) {
            audio_files.push(entry.path().to_path_buf());
        }
    }

    if audio_files.is_empty() {
        println!("⚠️  No audio files found in folder");
        return;
    }

    println!("✅ Found {} audio files:\n", audio_files.len());

    for (idx, file) in audio_files.iter().enumerate() {
        println!("  {}. {}", idx + 1, file.display());
    }

    print!("\n┌─ QUALITY SELECTION ─────────────────────┐");
    println!("│ 1) Cinema    (320kbps, Lossless)      │");
    println!("│ 2) Balanced  (192kbps, Lossy)         │");
    println!("│ 3) EcoBattery (48kbps, Ultra-low)    │");
    println!("└─────────────────────────────────────────┘");

    print!("\nSelect quality (1-3): ");
    io::stdout().flush().unwrap();

    let mut quality = String::new();
    io::stdin().read_line(&mut quality).unwrap();

    let quality_name = match quality.trim() {
        "1" => "Cinema",
        "2" => "Balanced",
        "3" => "EcoBattery",
        _ => {
            println!("❌ Invalid quality selection");
            return;
        }
    };

    println!("\n🔄 Converting {} files to {} quality...\n", audio_files.len(), quality_name);

    for (idx, wav_file) in audio_files.iter().enumerate() {
        let file_name = wav_file.file_stem().unwrap().to_string_lossy();
        let output = wav_file.parent().unwrap().join(format!("{}.mpt4", file_name));

        print!("  [{}/{}] Converting: {} ... ", idx + 1, audio_files.len(), file_name);
        io::stdout().flush().unwrap();

        // Note: Real implementation would decode MP3/FLAC to WAV first
        if let Err(e) = AudioConverter::wav_to_mpt4_cinema(wav_file, &output) {
            println!("❌ Error: {}", e);
        } else {
            if let Ok(metadata) = std::fs::metadata(&output) {
                let size_mb = metadata.len() as f64 / (1024.0 * 1024.0);
                println!("✅ ({:.2} MB)", size_mb);
            } else {
                println!("✅");
            }
        }
    }

    println!("\n✨ Conversion complete!");
    println!("📁 Output files saved to: {}", path);
}

fn convert_single_file() {
    print!("\nEnter input file path: ");
    io::stdout().flush().unwrap();

    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    let input = input.trim();

    if !std::path::Path::new(input).exists() {
        println!("❌ File not found: {}", input);
        return;
    }

    print!("Enter output file path (or press Enter for default): ");
    io::stdout().flush().unwrap();

    let mut output = String::new();
    io::stdin().read_line(&mut output).unwrap();
    let output = output.trim();

    let output = if output.is_empty() {
        let p = PathBuf::from(input);
        p.with_extension("mpt4").to_string_lossy().to_string()
    } else {
        output.to_string()
    };

    println!("\n┌─ QUALITY SELECTION ─────────────────────┐");
    println!("│ 1) Cinema    (320kbps, Lossless)      │");
    println!("│ 2) Balanced  (192kbps, Lossy)         │");
    println!("│ 3) EcoBattery (48kbps, Ultra-low)    │");
    println!("└─────────────────────────────────────────┘");

    print!("\nSelect quality (1-3): ");
    io::stdout().flush().unwrap();

    let mut quality = String::new();
    io::stdin().read_line(&mut quality).unwrap();

    print!("\n🔄 Converting: {} ... ", input);
    io::stdout().flush().unwrap();

    let result = match quality.trim() {
        "1" => AudioConverter::wav_to_mpt4_cinema(input, &output),
        "2" => AudioConverter::wav_to_mpt4_balanced(input, &output),
        "3" => AudioConverter::wav_to_mpt4_eco(input, &output),
        _ => {
            println!("❌ Invalid quality");
            return;
        }
    };

    match result {
        Ok(_) => {
            if let Ok(metadata) = std::fs::metadata(&output) {
                let size_mb = metadata.len() as f64 / (1024.0 * 1024.0);
                println!("✅ Done ({:.2} MB)", size_mb);
                println!("💾 Output: {}", output);
            }
        }
        Err(e) => println!("❌ Error: {}", e),
    }
}

fn show_about() {
    println!("\n╔════════════════════════════════════════════════════════╗");
    println!("║          MOTOR DE AUDIO - MPT4.5 CODEC               ║");
    println!("║                                                        ║");
    println!("║  🚀 High-Performance Audio Codec for Streaming       ║");
    println!("║  📱 Optimized for Android & Mobile Platforms         ║");
    println!("║  ⚡ Zero Garbage Collection Overhead                  ║");
    println!("║                                                        ║");
    println!("║  Three Quality Categories:                            ║");
    println!("║                                                        ║");
    println!("║  🎬 Cinema    - Maximum quality (320kbps+)           ║");
    println!("║                - Lossless compression                 ║");
    println!("║                - Full metadata support                ║");
    println!("║                - Use: Offline storage, Reference      ║");
    println!("║                                                        ║");
    println!("║  ⚖️  Balanced  - Medium quality (192kbps)             ║");
    println!("║                - Lossy compression                    ║");
    println!("║                - Minimal metadata                     ║");
    println!("║                - Use: Live streaming, Regular net     ║");
    println!("║                                                        ║");
    println!("║  🔋 EcoBattery - Ultra-low bitrate (48kbps)          ║");
    println!("║                - Maximum compression                  ║");
    println!("║                - Audio only (no metadata)             ║");
    println!("║                - Use: Battery mode, Slow connection   ║");
    println!("║                                                        ║");
    println!("║  🎵 Supported Formats: WAV, MP3, FLAC (via conversion)║");
    println!("║                                                        ║");
    println!("║  💡 For MP3/FLAC support, convert to WAV first:      ║");
    println!("║     ffmpeg -i input.mp3 -acodec pcm_s32le output.wav ║");
    println!("║                                                        ║");
    println!("║  License: MIT                                         ║");
    println!("║  Author: SiriusMagic <sarangoadonis52@gmail.com>      ║");
    println!("╚════════════════════════════════════════════════════════╝\n");
}
