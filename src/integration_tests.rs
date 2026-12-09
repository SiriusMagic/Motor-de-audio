//! Full integration tests: All codecs + storage + versioning together

#[cfg(test)]
mod tests {
    use motor_audio::codec::audio_proprietary::{
        HiFiEncoder, HiFiDecoder, BalancedEncoder, BalancedDecoder, EcoEncoder, EcoDecoder,
    };
    use motor_audio::storage::{FlacContainer, MetadataBlock, VersionedMedia};

    const SAMPLE_RATE: u32 = 44100;

    /// Generate test audio (sine wave @ 440 Hz)
    fn generate_test_audio(duration_ms: u32, sample_rate: u32) -> Vec<f32> {
        let num_samples = (sample_rate as u32 * duration_ms) / 1000;
        let freq_hz = 440.0;
        let mut samples = Vec::new();

        for i in 0..num_samples {
            let t = (i as f32) / (sample_rate as f32);
            let sample = (2.0 * std::f32::consts::PI * freq_hz * t).sin() * 0.1;
            samples.push(sample);
        }

        samples
    }

    #[test]
    fn test_all_codecs_hifi() {
        let audio = generate_test_audio(100, SAMPLE_RATE);

        let mut encoder = HiFiEncoder::new(SAMPLE_RATE);
        let (compressed, bits) = encoder.encode(&audio);

        assert!(!compressed.is_empty());
        assert!(bits > 0);

        let mut decoder = HiFiDecoder::new(SAMPLE_RATE);
        let decoded = decoder.decode(&compressed);

        assert_eq!(decoded.len(), audio.len());
        // Hi-Fi should be bit-perfect or very close
        let error: f32 = audio.iter().zip(decoded.iter())
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>() / (audio.len() as f32);

        assert!(error < 0.01, "Hi-Fi reconstruction error: {}", error);
    }

    #[test]
    fn test_all_codecs_balanced() {
        let audio = generate_test_audio(100, SAMPLE_RATE);

        let mut encoder = BalancedEncoder::new(SAMPLE_RATE);
        let (compressed, bits) = encoder.encode(&audio);

        assert!(!compressed.is_empty());
        assert!(bits > 0);

        let mut decoder = BalancedDecoder::new(SAMPLE_RATE);
        let decoded = decoder.decode(&compressed);

        assert_eq!(decoded.len(), audio.len());
    }

    #[test]
    fn test_all_codecs_eco() {
        let audio = generate_test_audio(50, 22050); // ECO uses 22kHz

        let mut encoder = EcoEncoder::new();
        let (compressed, bits) = encoder.encode(&audio);

        assert!(!compressed.is_empty());
        assert!(bits > 0);

        let mut decoder = EcoDecoder::new();
        let decoded = decoder.decode(&compressed);

        assert_eq!(decoded.len(), audio.len());
    }

    #[test]
    fn test_codec_compression_ratios() {
        let audio = generate_test_audio(100, SAMPLE_RATE);
        let original_size = audio.len() * 4; // f32 = 4 bytes

        // Hi-Fi
        let mut encoder_hifi = HiFiEncoder::new(SAMPLE_RATE);
        let (compressed_hifi, _) = encoder_hifi.encode(&audio);
        let ratio_hifi = (compressed_hifi.len() as f32) / (original_size as f32);

        // Balanced
        let mut encoder_balanced = BalancedEncoder::new(SAMPLE_RATE);
        let (compressed_balanced, _) = encoder_balanced.encode(&audio);
        let ratio_balanced = (compressed_balanced.len() as f32) / (original_size as f32);

        println!(
            "Compression ratios: Hi-Fi={:.2}x, Balanced={:.2}x",
            1.0 / ratio_hifi,
            1.0 / ratio_balanced
        );

        // Balanced should compress better (lossy)
        assert!(ratio_balanced < ratio_hifi);
    }

    #[test]
    fn test_storage_flac_basic() {
        let path = "/tmp/test_integration.flac";
        let result = FlacContainer::create_with_padding(path, 256);

        assert!(result.is_ok());
        let mut container = result.unwrap();

        let mut metadata = MetadataBlock::new(1);
        metadata.set("ARTIST", "Test Artist");
        metadata.set("TITLE", "Test Song");

        let result = container.inject_metadata(metadata);
        assert!(result.is_ok());
    }

    #[test]
    fn test_versioning_basic() {
        let mut vm = VersionedMedia::new("test.flac");

        vm.current_state.insert("ARTIST".to_string(), "Artist v1".to_string());
        let commit1 = vm.commit("Add artist", "user");

        vm.current_state.insert("TITLE".to_string(), "Song Title".to_string());
        let commit2 = vm.commit("Add title", "user");

        assert_eq!(vm.commits.len(), 2);

        // Checkout first commit
        let result = vm.checkout(&commit1);
        assert!(result.is_ok());
        assert_eq!(vm.current_state.get("ARTIST"), Some(&"Artist v1".to_string()));
        assert_eq!(vm.current_state.get("TITLE"), None);

        // Checkout second commit
        let result = vm.checkout(&commit2);
        assert!(result.is_ok());
        assert_eq!(vm.current_state.get("ARTIST"), Some(&"Artist v1".to_string()));
        assert_eq!(vm.current_state.get("TITLE"), Some(&"Song Title".to_string()));
    }

    #[test]
    fn test_full_workflow() {
        // 1. Generate audio
        let audio_hifi = generate_test_audio(50, 48000);
        let audio_balanced = generate_test_audio(50, 44100);
        let audio_eco = generate_test_audio(50, 22050);

        // 2. Encode with all three codecs
        let mut encoder_hifi = HiFiEncoder::new(48000);
        let (compressed_hifi, bits_hifi) = encoder_hifi.encode(&audio_hifi);

        let mut encoder_balanced = BalancedEncoder::new(44100);
        let (compressed_balanced, bits_balanced) = encoder_balanced.encode(&audio_balanced);

        let mut encoder_eco = EcoEncoder::new();
        let (compressed_eco, bits_eco) = encoder_eco.encode(&audio_eco);

        println!("Compression sizes (bits): Hi-Fi={}, Balanced={}, ECO={}",
                 bits_hifi, bits_balanced, bits_eco);

        // 3. Decode back
        let mut decoder_hifi = HiFiDecoder::new(48000);
        let decoded_hifi = decoder_hifi.decode(&compressed_hifi);

        let mut decoder_balanced = BalancedDecoder::new(44100);
        let decoded_balanced = decoder_balanced.decode(&compressed_balanced);

        let mut decoder_eco = EcoDecoder::new();
        let decoded_eco = decoder_eco.decode(&compressed_eco);

        // 4. Verify
        assert_eq!(decoded_hifi.len(), audio_hifi.len());
        assert_eq!(decoded_balanced.len(), audio_balanced.len());
        assert_eq!(decoded_eco.len(), audio_eco.len());

        // 5. Create versioning + storage
        let mut vm = VersionedMedia::new("test.flac");
        vm.current_state.insert("CODEC_MODE".to_string(), "Hi-Fi".to_string());
        let _ = vm.commit("Add Hi-Fi codec", "encoder");

        vm.current_state.insert("BITRATE".to_string(), "320kbps".to_string());
        let _ = vm.commit("Set bitrate", "encoder");

        println!("Version history size: {} bytes", vm.history_size());
        println!("Total deltas: {}", vm.total_deltas());

        assert!(vm.history_size() > 0);
        assert_eq!(vm.total_deltas(), 2);
    }

    #[test]
    fn test_quality_vs_compression() {
        let audio = generate_test_audio(100, 44100);

        // Hi-Fi: lossless but large
        let mut encoder_hifi = HiFiEncoder::new(44100);
        let (compressed_hifi, _) = encoder_hifi.encode(&audio);
        let mut decoder_hifi = HiFiDecoder::new(44100);
        let decoded_hifi = decoder_hifi.decode(&compressed_hifi);

        // Balanced: lossy but smaller
        let mut encoder_balanced = BalancedEncoder::new(44100);
        let (compressed_balanced, _) = encoder_balanced.encode(&audio);
        let mut decoder_balanced = BalancedDecoder::new(44100);
        let decoded_balanced = decoder_balanced.decode(&compressed_balanced);

        // Calculate SNR (Signal-to-Noise Ratio)
        let snr_hifi = calculate_snr(&audio, &decoded_hifi);
        let snr_balanced = calculate_snr(&audio, &decoded_balanced);

        println!("SNR - Hi-Fi: {:.1} dB, Balanced: {:.1} dB", snr_hifi, snr_balanced);

        // Hi-Fi should have better quality (higher SNR)
        assert!(snr_hifi > snr_balanced, "Hi-Fi should have better SNR");

        // But Balanced should be smaller
        assert!(
            compressed_balanced.len() < compressed_hifi.len(),
            "Balanced should be smaller"
        );
    }

    fn calculate_snr(original: &[f32], reconstructed: &[f32]) -> f32 {
        let signal_power: f32 = original.iter().map(|s| s * s).sum::<f32>() / (original.len() as f32);
        let error: f32 = original
            .iter()
            .zip(reconstructed.iter())
            .map(|(o, r)| (o - r).powi(2))
            .sum::<f32>() / (original.len() as f32);

        10.0 * (signal_power / (error + 1e-10)).log10()
    }
}
