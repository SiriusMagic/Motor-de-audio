//! Transporte HTTP Streaming

use super::AudioTransport;
use crate::CompressionMode;

/// Streaming HTTP personalizado
pub struct HTTPTransport {
    server_url: String,
    compression_mode: CompressionMode,
    is_connected: bool,
}

impl HTTPTransport {
    /// Crear transporte HTTP
    pub fn new(server_url: &str, mode: CompressionMode) -> Result<Self, String> {
        if !server_url.starts_with("http://") && !server_url.starts_with("https://") {
            return Err("URL debe ser HTTP o HTTPS".to_string());
        }

        Ok(Self {
            server_url: server_url.to_string(),
            compression_mode: mode,
            is_connected: false,
        })
    }
}

impl AudioTransport for HTTPTransport {
    fn connect(&mut self) -> Result<(), String> {
        // Establecer conexión HTTP al servidor
        println!("Conectando a servidor HTTP: {}", self.server_url);
        self.is_connected = true;
        Ok(())
    }

    fn disconnect(&mut self) -> Result<(), String> {
        self.is_connected = false;
        Ok(())
    }

    fn send_frame(&self, frame: &[u8]) -> Result<(), String> {
        if !self.is_connected {
            return Err("No conectado al servidor HTTP".to_string());
        }

        // POST /stream con frame MMPT2 comprimido
        // Content-Type: audio/mmpt2
        // Content-Encoding: gzip (si es necesario)

        println!("Enviando {} bytes a HTTP", frame.len());

        Ok(())
    }

    fn latency_ms(&self) -> u32 {
        // HTTP: 100-500ms típico (depende de red y servidor)
        200
    }

    fn set_compression_mode(&mut self, mode: CompressionMode) -> Result<(), String> {
        self.compression_mode = mode;
        println!("Modo HTTP cambiado a: {:?}", mode);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_http_creation() {
        let http = HTTPTransport::new("http://localhost:8080/stream", CompressionMode::Balanced);
        assert!(http.is_ok());
    }

    #[test]
    fn test_http_invalid_url() {
        let http = HTTPTransport::new("not-a-url", CompressionMode::Balanced);
        assert!(http.is_err());
    }
}
