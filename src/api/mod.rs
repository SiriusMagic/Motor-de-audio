//! API de comunicación entre aplicación y motor de audio

pub mod channels;

use crate::{CompressionMode, PlaybackMode};
use crate::audio::EqPreset;
use std::path::PathBuf;

/// Comandos que la aplicación envía al motor
#[derive(Debug, Clone)]
pub enum AudioCommand {
    // Control de modos
    SetMode(CompressionMode),
    SetVolume(f32),
    SetPlaybackSpeed(f32),
    SetPlaybackMode(PlaybackMode),
    SetSleepTimer(u32), // milliseconds (0 para desactivar)
    SetEqPreset(EqPreset),
    SetLoudnessNormalization(bool), // true para activar

    // Transporte
    SetTransport(TransportMode),
    SetDeviceAddress(String),

    // Playlist
    LoadTrack(PathBuf),
    Play,
    Pause,
    Stop,
    Seek(u32), // milliseconds

    // Acceso a módulos (via offset en header)
    GetLyrics,         // Acceder al módulo de Lyrics del archivo actual
    GetCover,          // Acceder al módulo de Cover del archivo actual
    SearchWithinLyrics(String), // Buscar DENTRO de las letras del archivo actual

    // Conexión
    Connect,
    Disconnect,
}

/// Modos de transporte de audio
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    Local,     // Archivo local / altavoz del teléfono
    Bluetooth, // A cascos/altavoces Bluetooth
    WiFi,      // AirPlay, Chromecast, DLNA
    HTTP,      // Streaming HTTP
}

/// Estado actual de reproducción
#[derive(Debug, Clone)]
pub struct PlaybackStatus {
    pub is_playing: bool,
    pub current_ms: u32,
    pub total_ms: u32,
    pub mode: CompressionMode,
    pub playback_mode: PlaybackMode,
    pub transport: TransportMode,
    pub device: Option<String>,
    pub volume: f32,
    pub playback_speed: f32,
    pub sleep_timer_ms: u32,     // 0 = no timer
    pub sleep_timer_remaining_ms: u32, // tiempo restante
    pub eq_preset: EqPreset,
    pub loudness_normalization_enabled: bool,
}

impl Default for PlaybackStatus {
    fn default() -> Self {
        Self {
            is_playing: false,
            current_ms: 0,
            total_ms: 0,
            mode: CompressionMode::Balanced,
            playback_mode: PlaybackMode::Normal,
            transport: TransportMode::Local,
            device: None,
            volume: 1.0,
            playback_speed: 1.0,
            sleep_timer_ms: 0,
            sleep_timer_remaining_ms: 0,
            eq_preset: EqPreset::Flat,
            loudness_normalization_enabled: false,
        }
    }
}

/// Respuestas que el motor envía a la aplicación
#[derive(Debug, Clone)]
pub enum AudioResponse {
    // Estado
    StatusChanged(PlaybackStatus),
    ModeChanged(CompressionMode),
    PlaybackModeChanged(PlaybackMode),
    TransportChanged(TransportMode),
    SleepTimerUpdate(u32), // ms remaining

    // Datos
    Lyrics(Vec<(u32, String)>), // [(timestamp_ms, text), ...]
    Metadata(MetadataResponse),
    Progress(u32),              // ms

    // Conexión
    Connected(String),
    Disconnected,

    // Errores
    Error(String),
}

/// Respuesta de metadata
#[derive(Debug, Clone)]
pub struct MetadataResponse {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub genre: String,
    pub duration_ms: u32,
    pub has_cover: bool,
}

impl Default for MetadataResponse {
    fn default() -> Self {
        Self {
            artist: String::new(),
            title: String::new(),
            album: String::new(),
            genre: String::new(),
            duration_ms: 0,
            has_cover: false,
        }
    }
}
