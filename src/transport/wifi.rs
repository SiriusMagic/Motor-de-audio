//! Transporte Wi-Fi (AirPlay, Chromecast, DLNA)

use super::AudioTransport;
use crate::CompressionMode;

/// Protocolos Wi-Fi soportados
#[derive(Debug, Clone, Copy)]
pub enum WiFiProtocol {
    AirPlay,    // Apple
    Chromecast, // Google
    DLNA,       // Universal
    Custom,     // HTTP personalizado
}

/// Transporte Wi-Fi para altavoces de red
pub struct WiFiTransport {
    device_address: String,
    protocol: WiFiProtocol,
    compression_mode: CompressionMode,
    is_connected: bool,
}

impl WiFiTransport {
    /// Crear nuevo transporte Wi-Fi
    pub fn new(device_address: &str, mode: CompressionMode) -> Result<Self, String> {
        // Detectar protocolo basado en dispositivo
        let protocol = if device_address.contains("airplay") {
            WiFiProtocol::AirPlay
        } else if device_address.contains("chromecast") {
            WiFiProtocol::Chromecast
        } else if device_address.contains("dlna") {
            WiFiProtocol::DLNA
        } else {
            WiFiProtocol::Custom
        };

        Ok(Self {
            device_address: device_address.to_string(),
            protocol,
            compression_mode: mode,
            is_connected: false,
        })
    }
}

impl AudioTransport for WiFiTransport {
    fn connect(&mut self) -> Result<(), String> {
        // En producción: descubrir dispositivo mDNS, establecer sesión HTTP
        println!(
            "Conectando a Wi-Fi {:?}: {}",
            self.protocol, self.device_address
        );
        self.is_connected = true;
        Ok(())
    }

    fn disconnect(&mut self) -> Result<(), String> {
        println!("Desconectando de Wi-Fi: {}", self.device_address);
        self.is_connected = false;
        Ok(())
    }

    fn send_frame(&self, frame: &[u8]) -> Result<(), String> {
        if !self.is_connected {
            return Err("No conectado a Wi-Fi".to_string());
        }

        // Enviar via HTTP POST según protocolo
        match self.protocol {
            WiFiProtocol::AirPlay => {
                // POST /audio con frame MMPT2 comprimido
                // Latencia: 20-50ms
            }
            WiFiProtocol::Chromecast => {
                // gRPC MediaRenderer.Feed()
                // Latencia: 20-50ms
            }
            WiFiProtocol::DLNA => {
                // UPnP/SOAP AVTransport.SetAVTransportURI()
                // Latencia: 50-100ms
            }
            WiFiProtocol::Custom => {
                // HTTP streaming personalizado
                // Latencia: variable
            }
        }

        Ok(())
    }

    fn latency_ms(&self) -> u32 {
        match self.protocol {
            WiFiProtocol::AirPlay => 30,
            WiFiProtocol::Chromecast => 40,
            WiFiProtocol::DLNA => 75,
            WiFiProtocol::Custom => 50,
        }
    }

    fn set_compression_mode(&mut self, mode: CompressionMode) -> Result<(), String> {
        self.compression_mode = mode;
        println!(
            "Modo Wi-Fi {:?} cambiado a: {:?}",
            self.protocol, mode
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wifi_airplay_creation() {
        let wifi = WiFiTransport::new("airplay-device", CompressionMode::Balanced);
        assert!(wifi.is_ok());
    }

    #[test]
    fn test_wifi_chromecast_creation() {
        let wifi = WiFiTransport::new("chromecast-speaker", CompressionMode::Balanced);
        assert!(wifi.is_ok());
    }

    #[test]
    fn test_wifi_latency() {
        let wifi = WiFiTransport::new("airplay-device", CompressionMode::Balanced).unwrap();
        assert!(wifi.latency_ms() > 0);
    }
}
