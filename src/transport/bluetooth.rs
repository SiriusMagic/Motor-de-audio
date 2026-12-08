//! Transporte Bluetooth A2DP ultra-low-latency

use super::AudioTransport;
use crate::CompressionMode;

/// Transporte Bluetooth para cascos/altavoces
pub struct BluetoothTransport {
    device_address: String,
    compression_mode: CompressionMode,
    is_connected: bool,
    mtu: usize, // Max Transmission Unit (típicamente 672 bytes para LE Audio)
}

impl BluetoothTransport {
    /// Crear nuevo transporte Bluetooth
    pub fn new(device_address: &str, mode: CompressionMode) -> Result<Self, String> {
        Ok(Self {
            device_address: device_address.to_string(),
            compression_mode: mode,
            is_connected: false,
            mtu: 672, // LE Audio MTU
        })
    }

    /// Fragmentar frame si excede MTU
    fn fragment_frame(&self, frame: &[u8]) -> Vec<Vec<u8>> {
        frame
            .chunks(self.mtu)
            .map(|chunk| chunk.to_vec())
            .collect()
    }
}

impl AudioTransport for BluetoothTransport {
    fn connect(&mut self) -> Result<(), String> {
        // En Android: BluetoothSocket.connect()
        // En iOS: CBPeripheral.discoverServices()
        println!("Conectando a Bluetooth: {}", self.device_address);
        self.is_connected = true;
        Ok(())
    }

    fn disconnect(&mut self) -> Result<(), String> {
        println!("Desconectando de Bluetooth: {}", self.device_address);
        self.is_connected = false;
        Ok(())
    }

    fn send_frame(&self, frame: &[u8]) -> Result<(), String> {
        if !self.is_connected {
            return Err("No conectado a Bluetooth".to_string());
        }

        // Fragmentar si es necesario
        let fragments = self.fragment_frame(frame);

        for (_i, fragment) in fragments.iter().enumerate() {
            // En producción: JNI para Android / Objective-C para iOS
            // Enviar fragment al socket Bluetooth
            // self.write_to_socket(fragment)?;
        }

        Ok(())
    }

    fn latency_ms(&self) -> u32 {
        // Bluetooth LE: 5-15ms típico
        10
    }

    fn set_compression_mode(&mut self, mode: CompressionMode) -> Result<(), String> {
        // Cambiar modo en tiempo real (ultrarápido)
        self.compression_mode = mode;

        // El siguiente frame se codificará con el nuevo modo
        println!("Modo Bluetooth cambiado a: {:?}", mode);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bluetooth_creation() {
        let bt = BluetoothTransport::new("HC-05", CompressionMode::Balanced);
        assert!(bt.is_ok());
    }

    #[test]
    fn test_bluetooth_connect_disconnect() {
        let mut bt = BluetoothTransport::new("HC-05", CompressionMode::Balanced).unwrap();
        assert!(bt.connect().is_ok());
        assert!(bt.disconnect().is_ok());
    }

    #[test]
    fn test_bluetooth_latency() {
        let bt = BluetoothTransport::new("HC-05", CompressionMode::Balanced).unwrap();
        assert_eq!(bt.latency_ms(), 10);
    }

    #[test]
    fn test_mode_change_during_streaming() {
        let mut bt = BluetoothTransport::new("HC-05", CompressionMode::HiFi).unwrap();
        assert!(bt.connect().is_ok());

        // Cambiar a Balanced (ultrarápido)
        assert!(bt.set_compression_mode(CompressionMode::Balanced).is_ok());

        // Cambiar a ECO (ultrarápido)
        assert!(bt.set_compression_mode(CompressionMode::EcoBattery).is_ok());

        assert!(bt.disconnect().is_ok());
    }
}
