//! Error handling for Motor de Audio codec

use std::fmt;

/// Motor de Audio error types
#[derive(Debug, Clone)]
pub enum AudioError {
    /// Invalid configuration
    InvalidConfig(String),
    /// Encoding failed
    EncodingError(String),
    /// Decoding failed
    DecodingError(String),
    /// Buffer underrun
    BufferUnderrun,
    /// Buffer overrun
    BufferOverrun,
    /// Invalid audio format
    InvalidFormat,
    /// Network error
    NetworkError(String),
    /// I/O error
    IOError(String),
    /// Out of memory
    OutOfMemory,
    /// Platform not supported
    PlatformNotSupported,
    /// Unknown error
    Unknown(String),
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AudioError::InvalidConfig(msg) => write!(f, "Invalid configuration: {}", msg),
            AudioError::EncodingError(msg) => write!(f, "Encoding error: {}", msg),
            AudioError::DecodingError(msg) => write!(f, "Decoding error: {}", msg),
            AudioError::BufferUnderrun => write!(f, "Buffer underrun - audio too slow to play"),
            AudioError::BufferOverrun => write!(f, "Buffer overrun - too much data"),
            AudioError::InvalidFormat => write!(f, "Invalid audio format"),
            AudioError::NetworkError(msg) => write!(f, "Network error: {}", msg),
            AudioError::IOError(msg) => write!(f, "I/O error: {}", msg),
            AudioError::OutOfMemory => write!(f, "Out of memory"),
            AudioError::PlatformNotSupported => write!(f, "Platform not supported"),
            AudioError::Unknown(msg) => write!(f, "Unknown error: {}", msg),
        }
    }
}

impl std::error::Error for AudioError {}

/// Result type for Motor de Audio operations
pub type AudioResult<T> = Result<T, AudioError>;

/// Error recovery strategy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryStrategy {
    /// Fail immediately
    Fail,
    /// Retry with exponential backoff
    RetryExponential,
    /// Skip corrupted frame and continue
    SkipFrame,
    /// Fallback to lower quality
    FallbackQuality,
    /// Resynchronize to next valid frame
    Resync,
}

/// Error handler for resilient playback
pub struct ErrorHandler {
    max_retries: u32,
    recovery_strategy: RecoveryStrategy,
    error_count: u32,
}

impl ErrorHandler {
    /// Create new error handler
    pub fn new(strategy: RecoveryStrategy) -> Self {
        Self {
            max_retries: 3,
            recovery_strategy: strategy,
            error_count: 0,
        }
    }

    /// Handle error based on strategy
    pub fn handle_error(&mut self, error: &AudioError) -> AudioResult<()> {
        self.error_count += 1;

        match self.recovery_strategy {
            RecoveryStrategy::Fail => Err(error.clone()),
            RecoveryStrategy::RetryExponential => {
                if self.error_count <= self.max_retries {
                    // Calculate exponential backoff: 2^retry_count ms
                    let backoff_ms = 2u32.pow(self.error_count - 1);
                    std::thread::sleep(std::time::Duration::from_millis(backoff_ms as u64));
                    Ok(())
                } else {
                    Err(error.clone())
                }
            }
            RecoveryStrategy::SkipFrame => {
                log::warn!("Skipping frame due to: {}", error);
                Ok(())
            }
            RecoveryStrategy::FallbackQuality => {
                log::warn!("Falling back to lower quality: {}", error);
                Ok(())
            }
            RecoveryStrategy::Resync => {
                log::info!("Resynchronizing stream: {}", error);
                Ok(())
            }
        }
    }

    /// Get error count
    pub fn error_count(&self) -> u32 {
        self.error_count
    }

    /// Reset error count
    pub fn reset(&mut self) {
        self.error_count = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = AudioError::InvalidConfig("test".to_string());
        assert!(err.to_string().contains("Invalid configuration"));
    }

    #[test]
    fn test_error_handler() {
        let mut handler = ErrorHandler::new(RecoveryStrategy::SkipFrame);
        let error = AudioError::InvalidFormat;
        assert!(handler.handle_error(&error).is_ok());
        assert_eq!(handler.error_count(), 1);
    }
}
