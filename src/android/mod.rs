//! Android Integration via JNI

pub mod jni;
pub mod bluetooth;
pub mod audio_track;

pub use jni::{JavaAudioEngine, on_bluetooth_connected, on_bluetooth_disconnected, on_audio_buffer_needed, on_error};
pub use bluetooth::{BluetoothManager, BluetoothDevice, BluetoothState};
pub use audio_track::{AudioTrackManager, AudioTrackState};

#[derive(Debug, Clone)]
pub struct AndroidConfig {
    pub sample_rate: u32,
    pub channels: u8,
    pub bit_depth: u8,
    pub use_low_latency: bool,
}

impl Default for AndroidConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            channels: 2,
            bit_depth: 16,
            use_low_latency: false,
        }
    }
}

pub struct AndroidManager {
    config: AndroidConfig,
    bluetooth: Option<BluetoothManager>,
    audio_track: Option<AudioTrackManager>,
}

impl AndroidManager {
    pub fn new(config: AndroidConfig, java_engine: *mut std::os::raw::c_void) -> Result<Self, String> {
        println!("[Android] Initializing: {:?}", config);
        let bluetooth = Some(BluetoothManager::new(java_engine));
        let audio_track = Some(AudioTrackManager::new(
            java_engine,
            config.sample_rate,
            config.channels,
            config.bit_depth,
        )?);
        Ok(Self {
            config,
            bluetooth,
            audio_track,
        })
    }

    pub fn bluetooth(&mut self) -> Option<&mut BluetoothManager> {
        self.bluetooth.as_mut()
    }

    pub fn audio_track(&mut self) -> Option<&mut AudioTrackManager> {
        self.audio_track.as_mut()
    }

    pub fn config(&self) -> &AndroidConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_android_config_default() {
        let config = AndroidConfig::default();
        assert_eq!(config.sample_rate, 48000);
    }

    #[test]
    fn test_android_manager_creation() {
        let config = AndroidConfig::default();
        let result = AndroidManager::new(config, std::ptr::null_mut());
        assert!(result.is_ok());
    }
}
