//! Modos de transporte de audio (Bluetooth, Wi-Fi, Local, HTTP)

pub mod bluetooth;
pub mod wifi;
pub mod local;
pub mod http_streaming;

pub use bluetooth::BluetoothTransport;
pub use wifi::WiFiTransport;
pub use local::LocalTransport;
pub use http_streaming::HTTPTransport;

use crate::api::TransportMode;
use crate::CompressionMode;

/// Trait genérico para transporte
pub trait AudioTransport: Send + Sync {
    /// Conectar al dispositivo
    fn connect(&mut self) -> Result<(), String>;

    /// Desconectar
    fn disconnect(&mut self) -> Result<(), String>;

    /// Enviar frame de audio comprimido
    fn send_frame(&self, frame: &[u8]) -> Result<(), String>;

    /// Latencia típica en ms
    fn latency_ms(&self) -> u32;

    /// Cambiar modo de compresión
    fn set_compression_mode(&mut self, mode: CompressionMode) -> Result<(), String>;
}

/// Factory para crear transporte
pub fn create_transport(
    mode: TransportMode,
    device: &str,
    compression: CompressionMode,
) -> Result<Box<dyn AudioTransport>, String> {
    match mode {
        TransportMode::Bluetooth => {
            Ok(Box::new(BluetoothTransport::new(device, compression)?))
        }
        TransportMode::WiFi => Ok(Box::new(WiFiTransport::new(device, compression)?)),
        TransportMode::Local => {
            Ok(Box::new(LocalTransport::new(compression)?))
        }
        TransportMode::HTTP => {
            Ok(Box::new(HTTPTransport::new(device, compression)?))
        }
    }
}
