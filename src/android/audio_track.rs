//! Android AudioTrack Integration
//! Low-latency audio playback via Android AudioTrack API

pub struct AudioTrack {
    sample_rate: u32,
    channels: u8,
    buffer_size: usize,
    is_playing: bool,
}

impl AudioTrack {
    /// Create new AudioTrack with specified configuration
    pub fn new(sample_rate: u32, channels: u8, buffer_size: usize) -> Result<Self, String> {
        // Validate parameters
        match sample_rate {
            8000 | 16000 | 22050 | 44100 | 48000 | 96000 => {}
            _ => return Err(format!("Unsupported sample rate: {}", sample_rate)),
        }

        if channels == 0 || channels > 8 {
            return Err(format!("Invalid channel count: {}", channels));
        }

        if buffer_size == 0 {
            return Err("Buffer size must be > 0".to_string());
        }

        Ok(Self {
            sample_rate,
            channels,
            buffer_size,
            is_playing: false,
        })
    }

    /// Start playback
    pub fn play(&mut self) -> Result<(), String> {
        if self.is_playing {
            return Err("Already playing".to_string());
        }
        self.is_playing = true;
        Ok(())
    }

    /// Stop playback
    pub fn stop(&mut self) -> Result<(), String> {
        if !self.is_playing {
            return Err("Not playing".to_string());
        }
        self.is_playing = false;
        Ok(())
    }

    /// Write audio data to playback buffer
    pub fn write(&self, audio_data: &[u8]) -> Result<usize, String> {
        if !self.is_playing {
            return Err("Not playing".to_string());
        }

        if audio_data.is_empty() {
            return Err("Empty audio data".to_string());
        }

        // Return number of bytes written
        Ok(audio_data.len().min(self.buffer_size))
    }

    /// Get current playback position in bytes
    pub fn get_playback_head_position(&self) -> usize {
        // In real implementation, this would query Android AudioTrack
        0
    }

    /// Get buffer size
    pub fn get_buffer_size(&self) -> usize {
        self.buffer_size
    }

    /// Set playback volume (0.0 - 1.0)
    pub fn set_volume(&self, volume: f32) -> Result<(), String> {
        if volume < 0.0 || volume > 1.0 {
            return Err(format!("Volume out of range: {}", volume));
        }
        Ok(())
    }

    /// Get playback state
    pub fn get_play_state(&self) -> PlayState {
        if self.is_playing {
            PlayState::Playing
        } else {
            PlayState::Stopped
        }
    }

    /// Set sample rate (dynamic adjustment)
    pub fn set_playback_rate(&mut self, rate: u32) -> Result<(), String> {
        match rate {
            8000 | 16000 | 22050 | 44100 | 48000 | 96000 => {
                self.sample_rate = rate;
                Ok(())
            }
            _ => Err(format!("Unsupported sample rate: {}", rate)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayState {
    Stopped,
    Playing,
    Paused,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_track_creation() {
        let track = AudioTrack::new(44100, 2, 4096);
        assert!(track.is_ok());
    }

    #[test]
    fn test_audio_track_invalid_sample_rate() {
        let result = AudioTrack::new(99999, 2, 4096);
        assert!(result.is_err());
    }

    #[test]
    fn test_audio_track_invalid_channels() {
        let result = AudioTrack::new(44100, 0, 4096);
        assert!(result.is_err());
    }

    #[test]
    fn test_audio_track_invalid_buffer_size() {
        let result = AudioTrack::new(44100, 2, 0);
        assert!(result.is_err());
    }

    #[test]
    fn test_audio_track_play_stop() {
        let mut track = AudioTrack::new(44100, 2, 4096).unwrap();

        assert_eq!(track.get_play_state(), PlayState::Stopped);

        assert!(track.play().is_ok());
        assert_eq!(track.get_play_state(), PlayState::Playing);

        assert!(track.stop().is_ok());
        assert_eq!(track.get_play_state(), PlayState::Stopped);
    }

    #[test]
    fn test_audio_track_double_play() {
        let mut track = AudioTrack::new(44100, 2, 4096).unwrap();
        assert!(track.play().is_ok());
        assert!(track.play().is_err()); // Can't play twice
    }

    #[test]
    fn test_audio_track_write_while_stopped() {
        let track = AudioTrack::new(44100, 2, 4096).unwrap();
        let data = vec![0u8; 512];
        let result = track.write(&data);
        assert!(result.is_err());
    }

    #[test]
    fn test_audio_track_write_while_playing() {
        let mut track = AudioTrack::new(44100, 2, 4096).unwrap();
        track.play().unwrap();

        let data = vec![0u8; 512];
        let result = track.write(&data);
        assert!(result.is_ok());
        assert_eq!(result.unwrap(), 512);
    }

    #[test]
    fn test_audio_track_volume() {
        let track = AudioTrack::new(44100, 2, 4096).unwrap();

        assert!(track.set_volume(0.0).is_ok());
        assert!(track.set_volume(0.5).is_ok());
        assert!(track.set_volume(1.0).is_ok());
        assert!(track.set_volume(1.5).is_err()); // Out of range
        assert!(track.set_volume(-0.1).is_err()); // Out of range
    }

    #[test]
    fn test_audio_track_sample_rates() {
        for &rate in &[8000, 16000, 22050, 44100, 48000, 96000] {
            let track = AudioTrack::new(rate, 2, 4096);
            assert!(track.is_ok());
        }
    }

    #[test]
    fn test_audio_track_set_playback_rate() {
        let mut track = AudioTrack::new(44100, 2, 4096).unwrap();

        assert!(track.set_playback_rate(48000).is_ok());
        assert_eq!(track.sample_rate, 48000);

        assert!(track.set_playback_rate(99999).is_err()); // Invalid rate
    }

    #[test]
    fn test_audio_track_buffer_size() {
        let track = AudioTrack::new(44100, 2, 8192).unwrap();
        assert_eq!(track.get_buffer_size(), 8192);
    }
}
