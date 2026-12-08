//! Transporte Local (altavoz del teléfono)

use super::AudioTransport;
use crate::CompressionMode;

/// Transporte local: altavoz del teléfono
pub struct LocalTransport {
    compression_mode: CompressionMode,
    is_connected: bool,
}

impl LocalTransport {
    /// Crear transporte local
    pub fn new(mode: CompressionMode) -> Result<Self, String> {
        Ok(Self {
            compression_mode: mode,
            is_connected: false,
        })
    }
}

impl AudioTransport for LocalTransport {
    fn connect(&mut self) -> Result<(), String> {
        // En Android: AudioTrack.play()
        // En iOS: AVAudioSession + AVAudioEngine
        println!("Usando altavoz local");
        self.is_connected = true;
        Ok(())
    }

    fn disconnect(&mut self) -> Result<(), String> {
        self.is_connected = false;
        Ok(())
    }

    fn send_frame(&self, frame: &[u8]) -> Result<(), String> {
        if !self.is_connected {
            return Err("Altavoz local no conectado".to_string());
        }

        // Enviar al driver de audio del SO
        // Android: AudioTrack.write(frame, offset, size)
        // iOS: AVAudioPlayerNode.scheduleBuffer()

        Ok(())
    }

    fn latency_ms(&self) -> u32 {
        // Latencia del altavoz local: 1-5ms típico
        3
    }

    fn set_compression_mode(&mut self, mode: CompressionMode) -> Result<(), String> {
        self.compression_mode = mode;
        println!("Modo local cambiado a: {:?}", mode);
        Ok(())
    }
}
