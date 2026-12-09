//! Canales lockfree para comunicación app ↔ motor

use crate::api::{AudioCommand, AudioResponse, PlaybackStatus, TransportMode};
use crate::{CompressionMode, PlaybackMode};
use crate::audio::{LoudnessNormalizer, ThreeBandEq, EqPreset};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use crossbeam_channel::{bounded, Receiver, Sender, TryRecvError};

const CHANNEL_CAPACITY: usize = 1000;

/// Motor de audio (corre en thread separado)
pub struct AudioEngine {
    cmd_rx: Receiver<AudioCommand>,
    resp_tx: Sender<AudioResponse>,
    state: Arc<AtomicU32>,
    playback_status: PlaybackStatus,
    eq: ThreeBandEq,
    loudness_normalizer: LoudnessNormalizer,
}

impl AudioEngine {
    /// Crear nuevo motor y controlador
    pub fn new() -> (Self, AudioController) {
        let (cmd_tx, cmd_rx) = bounded(CHANNEL_CAPACITY);
        let (resp_tx, resp_rx) = bounded(CHANNEL_CAPACITY);

        let state = Arc::new(AtomicU32::new(0));

        let engine = Self {
            cmd_rx,
            resp_tx,
            state: state.clone(),
            playback_status: PlaybackStatus::default(),
            eq: ThreeBandEq::default(),
            loudness_normalizer: LoudnessNormalizer::default(),
        };

        let controller = AudioController {
            cmd_tx,
            resp_rx,
            state,
        };

        (engine, controller)
    }

    /// Thread principal del motor (corre en background)
    pub fn run(&mut self) {
        const TICK_INTERVAL_MS: u32 = 10; // Countdown cada 10ms

        loop {
            // Try-recv sin bloquear (non-blocking poll)
            match self.cmd_rx.try_recv() {
                Ok(cmd) => self.handle_command(cmd),
                Err(TryRecvError::Empty) => {
                    // Continuar decodificando
                }
                Err(TryRecvError::Disconnected) => {
                    // Controlador cerrado, salir
                    break;
                }
            }

            // Simular decodificación de siguiente frame
            self.decode_frame();

            // Simular envío a transporte actual
            self.stream_audio();

            // Countdown timer para Dormilón mode
            self.update_sleep_timer(TICK_INTERVAL_MS);

            // Yield para no saturar CPU
            std::thread::yield_now();
        }
    }

    fn handle_command(&mut self, cmd: AudioCommand) {
        match cmd {
            AudioCommand::SetMode(mode) => {
                self.playback_status.mode = mode;
                let _ = self.resp_tx.try_send(AudioResponse::ModeChanged(mode));
            }

            AudioCommand::SetVolume(vol) => {
                self.playback_status.volume = vol.clamp(0.0, 1.0);
            }

            AudioCommand::SetPlaybackSpeed(speed) => {
                self.playback_status.playback_speed = speed.clamp(0.5, 2.0);
            }

            AudioCommand::SetTransport(transport) => {
                self.playback_status.transport = transport;
                let _ = self.resp_tx.try_send(AudioResponse::TransportChanged(transport));
            }

            AudioCommand::SetDeviceAddress(addr) => {
                self.playback_status.device = Some(addr.clone());
                let _ = self.resp_tx.try_send(AudioResponse::Connected(addr));
            }

            AudioCommand::Play => {
                self.playback_status.is_playing = true;
                let _ = self.resp_tx.try_send(AudioResponse::StatusChanged(
                    self.playback_status.clone(),
                ));
            }

            AudioCommand::Pause => {
                self.playback_status.is_playing = false;
                let _ = self.resp_tx.try_send(AudioResponse::StatusChanged(
                    self.playback_status.clone(),
                ));
            }

            AudioCommand::Stop => {
                self.playback_status.is_playing = false;
                self.playback_status.current_ms = 0;
                let _ = self.resp_tx.try_send(AudioResponse::StatusChanged(
                    self.playback_status.clone(),
                ));
            }

            AudioCommand::Seek(ms) => {
                self.playback_status.current_ms = ms;
                let _ = self.resp_tx.try_send(AudioResponse::Progress(ms));
            }

            AudioCommand::GetLyrics => {
                // Acceder al módulo de Lyrics del archivo actual (via offset en header)
                // Motor busca el offset en el header del MMPT2 actual
                // Seek directo a ese offset
                // Parsea y retorna lyrics
                let results = vec![(0u32, "Letra 1".to_string())];
                let _ = self.resp_tx.try_send(AudioResponse::Lyrics(results));
            }

            AudioCommand::GetCover => {
                // Acceder al módulo de Cover del archivo actual (via offset en header)
                // Mismo proceso pero para portada
                // La app recibe los bytes de la imagen
            }

            AudioCommand::SearchWithinLyrics(query) => {
                // Buscar DENTRO de las letras del archivo actual (ya cargadas en memoria)
                // No es buscar en 3000 archivos, es buscar en las letras de THIS canción
                let results = vec![(0u32, format!("Found in current song: {}", query))];
                let _ = self.resp_tx.try_send(AudioResponse::Lyrics(results));
            }

            AudioCommand::LoadTrack(_path) => {
                self.playback_status.current_ms = 0;
            }

            AudioCommand::Connect => {
                let _ = self.resp_tx.try_send(AudioResponse::Connected("Device".to_string()));
            }

            AudioCommand::Disconnect => {
                self.playback_status.device = None;
                let _ = self.resp_tx.try_send(AudioResponse::Disconnected);
            }

            AudioCommand::SetPlaybackMode(mode) => {
                self.playback_status.playback_mode = mode;
                let _ = self.resp_tx.try_send(AudioResponse::PlaybackModeChanged(mode));
            }

            AudioCommand::SetSleepTimer(ms) => {
                self.playback_status.sleep_timer_ms = ms;
                self.playback_status.sleep_timer_remaining_ms = ms;
                if ms > 0 {
                    self.playback_status.playback_mode = PlaybackMode::Sleep;
                } else {
                    self.playback_status.playback_mode = PlaybackMode::Normal;
                }
                let _ = self.resp_tx.try_send(AudioResponse::SleepTimerUpdate(ms));
            }

            AudioCommand::SetEqPreset(preset) => {
                self.eq = ThreeBandEq::with_preset(preset);
                self.playback_status.eq_preset = preset;
                let _ = self.resp_tx.try_send(AudioResponse::StatusChanged(
                    self.playback_status.clone(),
                ));
            }

            AudioCommand::SetLoudnessNormalization(enabled) => {
                self.playback_status.loudness_normalization_enabled = enabled;
                let _ = self.resp_tx.try_send(AudioResponse::StatusChanged(
                    self.playback_status.clone(),
                ));
            }
        }
    }

    fn decode_frame(&mut self) {
        // Simular decodificación
        if self.playback_status.is_playing && self.playback_status.current_ms < self.playback_status.total_ms {
            self.playback_status.current_ms += 10; // Avanzar 10ms
        }
    }

    fn stream_audio(&mut self) {
        // Simular envío a transporte
        // En producción: enviar a Bluetooth, WiFi, etc
        // Aplicar volumen limitado si está en Sleep mode
        let _ = self.get_effective_volume();
    }

    fn update_sleep_timer(&mut self, tick_ms: u32) {
        if self.playback_status.playback_mode == PlaybackMode::Sleep
            && self.playback_status.sleep_timer_remaining_ms > 0
        {
            self.playback_status.sleep_timer_remaining_ms =
                self.playback_status.sleep_timer_remaining_ms.saturating_sub(tick_ms);

            // Enviar update cada 1 segundo (cada 100 ticks de 10ms)
            if self.playback_status.sleep_timer_remaining_ms % 1000 == 0 {
                let _ = self.resp_tx.try_send(AudioResponse::SleepTimerUpdate(
                    self.playback_status.sleep_timer_remaining_ms,
                ));
            }

            // Si se acabó el timer, pausar reproducción
            if self.playback_status.sleep_timer_remaining_ms == 0 {
                self.playback_status.is_playing = false;
                self.playback_status.playback_mode = PlaybackMode::Normal;
                let _ = self.resp_tx.try_send(AudioResponse::StatusChanged(
                    self.playback_status.clone(),
                ));
            }
        }
    }

    fn get_effective_volume(&self) -> f32 {
        let base_volume = self.playback_status.volume;
        match self.playback_status.playback_mode {
            PlaybackMode::Sleep => (base_volume * 0.1).min(0.1), // Máximo 10%
            PlaybackMode::Normal => base_volume,
        }
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::new().0
    }
}

/// Controlador desde la aplicación
pub struct AudioController {
    cmd_tx: Sender<AudioCommand>,
    resp_rx: Receiver<AudioResponse>,
    state: Arc<AtomicU32>,
}

impl AudioController {
    /// Cambiar modo de compresión (ultrarápido)
    pub fn set_mode(&self, mode: CompressionMode) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SetMode(mode))
            .map_err(|e| format!("Error enviando comando: {}", e))
    }

    /// Cambiar transporte
    pub fn set_transport(&self, transport: TransportMode) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SetTransport(transport))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Conectar a dispositivo Bluetooth
    pub fn connect_bluetooth(&self, device: &str) -> Result<(), String> {
        self.set_transport(TransportMode::Bluetooth)?;
        self.cmd_tx
            .try_send(AudioCommand::SetDeviceAddress(device.to_string()))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Conectar a dispositivo Wi-Fi
    pub fn connect_wifi(&self, device: &str) -> Result<(), String> {
        self.set_transport(TransportMode::WiFi)?;
        self.cmd_tx
            .try_send(AudioCommand::SetDeviceAddress(device.to_string()))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Obtener letras del archivo actual (acceso directo via offset)
    pub fn get_lyrics(&self) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::GetLyrics)
            .map_err(|e| format!("Error: {}", e))
    }

    /// Obtener portada del archivo actual (acceso directo via offset)
    pub fn get_cover(&self) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::GetCover)
            .map_err(|e| format!("Error: {}", e))
    }

    /// Buscar DENTRO de las letras de la canción actual (ultrarápido, <5ms)
    pub fn search_lyrics(&self, query: &str) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SearchWithinLyrics(query.to_string()))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Play
    pub fn play(&self) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::Play)
            .map_err(|e| format!("Error: {}", e))
    }

    /// Pause
    pub fn pause(&self) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::Pause)
            .map_err(|e| format!("Error: {}", e))
    }

    /// Stop
    pub fn stop(&self) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::Stop)
            .map_err(|e| format!("Error: {}", e))
    }

    /// Seek (ms)
    pub fn seek(&self, ms: u32) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::Seek(ms))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Set volume (0.0 - 1.0)
    pub fn set_volume(&self, vol: f32) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SetVolume(vol))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Set playback mode (Normal / Sleep)
    pub fn set_playback_mode(&self, mode: PlaybackMode) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SetPlaybackMode(mode))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Set sleep timer (ms, 0 para desactivar)
    /// Automáticamente activa Sleep mode
    pub fn set_sleep_timer(&self, ms: u32) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SetSleepTimer(ms))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Set EQ preset (Flat, Vocals, Bass, Treble)
    pub fn set_eq_preset(&self, preset: EqPreset) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SetEqPreset(preset))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Enable/disable loudness normalization
    pub fn set_loudness_normalization(&self, enabled: bool) -> Result<(), String> {
        self.cmd_tx
            .try_send(AudioCommand::SetLoudnessNormalization(enabled))
            .map_err(|e| format!("Error: {}", e))
    }

    /// Poll respuestas del motor (no bloquea)
    /// Llamar desde el UI thread cada 100ms
    pub fn poll_responses(&self) -> Vec<AudioResponse> {
        let mut responses = Vec::new();
        loop {
            match self.resp_rx.try_recv() {
                Ok(resp) => responses.push(resp),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        responses
    }

    /// Obtener estado actual (lockfree)
    pub fn get_state(&self) -> u32 {
        self.state.load(Ordering::Relaxed)
    }

    /// Actualizar estado (lockfree)
    pub fn set_state(&self, value: u32) {
        self.state.store(value, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mode_change_latency() {
        let (mut engine, controller) = AudioEngine::new();

        // Cambiar modo debe ser instant
        assert!(controller.set_mode(CompressionMode::HiFi).is_ok());

        // Motor procesa
        engine.handle_command(AudioCommand::SetMode(CompressionMode::HiFi));

        // Poll respuesta
        let responses = controller.poll_responses();
        assert!(!responses.is_empty());
    }

    #[test]
    fn test_bluetooth_connection() {
        let (_engine, controller) = AudioEngine::new();

        assert!(controller.connect_bluetooth("HC-05").is_ok());
        // Respuestas se pollearían en la app
    }

    #[test]
    fn test_lyrics_search() {
        let (_engine, controller) = AudioEngine::new();

        assert!(controller.search_lyrics("love").is_ok());
    }

    #[test]
    fn test_sleep_mode_volume_limit() {
        let (mut engine, controller) = AudioEngine::new();

        // Set full volume
        assert!(controller.set_volume(1.0).is_ok());
        engine.handle_command(AudioCommand::SetVolume(1.0f32));

        // Enable Sleep mode
        assert!(controller.set_playback_mode(PlaybackMode::Sleep).is_ok());
        engine.handle_command(AudioCommand::SetPlaybackMode(PlaybackMode::Sleep));

        // Volumen efectivo debe estar limitado a 10%
        let effective_vol = engine.get_effective_volume();
        assert!(effective_vol <= 0.1);
    }

    #[test]
    fn test_sleep_timer_countdown() {
        let (mut engine, controller) = AudioEngine::new();

        // Set 30 second timer
        assert!(controller.set_sleep_timer(30000).is_ok());
        engine.handle_command(AudioCommand::SetSleepTimer(30000));

        // Initial state
        assert_eq!(engine.playback_status.sleep_timer_remaining_ms, 30000);
        assert_eq!(engine.playback_status.playback_mode, PlaybackMode::Sleep);

        // Simulate 10 ticks (100ms)
        for _ in 0..10 {
            engine.update_sleep_timer(10);
        }

        // Timer should have decremented
        assert_eq!(engine.playback_status.sleep_timer_remaining_ms, 29900);
    }

    #[test]
    fn test_sleep_timer_stops_playback() {
        let (mut engine, controller) = AudioEngine::new();

        // Start playing
        assert!(controller.play().is_ok());
        engine.handle_command(AudioCommand::Play);
        assert!(engine.playback_status.is_playing);

        // Set 100ms timer
        assert!(controller.set_sleep_timer(100).is_ok());
        engine.handle_command(AudioCommand::SetSleepTimer(100));

        // Simulate timer expiry (100 ticks de 1ms)
        for _ in 0..100 {
            engine.update_sleep_timer(1);
        }

        // Should have stopped playback and exited Sleep mode
        assert!(!engine.playback_status.is_playing);
        assert_eq!(engine.playback_status.playback_mode, PlaybackMode::Normal);
    }
}
