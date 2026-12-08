/// Integración Bluetooth A2DP via JNI
///
/// FLUJO:
/// 1. Motor solicita conectar a dispositivo Bluetooth
/// 2. JNI llama a Java BluetoothAdapter.startDiscovery()
/// 3. Java notifica cuando dispositivo está disponible
/// 4. Motor recibe callback on_bluetooth_connected
/// 5. Audio fluye via BluetoothSocket A2DP

use std::os::raw::c_void;

/// Estado de conexión Bluetooth
#[derive(Debug, Clone, PartialEq)]
pub enum BluetoothState {
    Disconnected,
    Discovering,
    Connected,
    Playing,
    Error(String),
}

/// Dispositivo Bluetooth descubierto
#[derive(Debug, Clone)]
pub struct BluetoothDevice {
    pub address: String,     // Format: "AA:BB:CC:DD:EE:FF"
    pub name: String,
    pub rssi: i32,           // Signal strength
    pub is_connected: bool,
}

/// Manager de Bluetooth via JNI
pub struct BluetoothManager {
    java_engine: *mut c_void,
    state: BluetoothState,
    connected_device: Option<BluetoothDevice>,
}

impl BluetoothManager {
    /// Crear manager (requiere puntero Java)
    pub fn new(java_engine: *mut c_void) -> Self {
        Self {
            java_engine,
            state: BluetoothState::Disconnected,
            connected_device: None,
        }
    }

    /// Iniciar búsqueda de dispositivos
    pub fn start_discovery(&mut self) -> Result<(), String> {
        if self.state != BluetoothState::Disconnected {
            return Err("Already in progress".to_string());
        }

        self.state = BluetoothState::Discovering;
        println!("[Bluetooth] Starting discovery...");

        // En producción: llamar a Java BluetoothAdapter.startDiscovery()
        // return self.call_java_start_discovery();

        Ok(())
    }

    /// Conectar a dispositivo específico
    pub fn connect_to_device(&mut self, device_address: &str) -> Result<(), String> {
        if device_address.is_empty() {
            return Err("Invalid device address".to_string());
        }

        println!("[Bluetooth] Connecting to: {}", device_address);

        // En producción: llamar a Java BluetoothSocket.connect()
        // return self.call_java_connect(device_address);

        self.state = BluetoothState::Connected;
        self.connected_device = Some(BluetoothDevice {
            address: device_address.to_string(),
            name: "Connected Device".to_string(),
            rssi: -50,
            is_connected: true,
        });

        Ok(())
    }

    /// Desconectar
    pub fn disconnect(&mut self) -> Result<(), String> {
        if self.state == BluetoothState::Disconnected {
            return Ok(());
        }

        println!("[Bluetooth] Disconnecting...");

        // En producción: llamar a Java BluetoothSocket.close()
        self.state = BluetoothState::Disconnected;
        self.connected_device = None;

        Ok(())
    }

    /// Enviar frame de audio
    pub fn send_audio_frame(&self, frame_data: &[u8]) -> Result<usize, String> {
        if self.state != BluetoothState::Playing {
            return Err("Not connected or not playing".to_string());
        }

        // En producción: escribir a BluetoothSocket OutputStream
        // self.call_java_write(frame_data)

        Ok(frame_data.len())
    }

    /// Obtener latencia estimada (ms)
    pub fn latency_ms(&self) -> u32 {
        // LE Audio: ~10ms, Classic A2DP: ~200-300ms
        if self.state == BluetoothState::Connected {
            200 // A2DP latency
        } else {
            0
        }
    }

    /// Cambiar modo de compresión en vivo
    pub fn set_compression_mode(&self, mode: u8) -> Result<(), String> {
        println!("[Bluetooth] Switching compression mode to: {}", mode);
        // En producción: notificar al decoder que cambie modo
        Ok(())
    }

    /// Obtener estado actual
    pub fn get_state(&self) -> BluetoothState {
        self.state.clone()
    }

    /// Obtener dispositivo conectado
    pub fn get_connected_device(&self) -> Option<&BluetoothDevice> {
        self.connected_device.as_ref()
    }
}

impl Drop for BluetoothManager {
    fn drop(&mut self) {
        let _ = self.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bluetooth_manager_creation() {
        let manager = BluetoothManager::new(std::ptr::null_mut());
        assert_eq!(manager.get_state(), BluetoothState::Disconnected);
    }

    #[test]
    fn test_bluetooth_device_creation() {
        let device = BluetoothDevice {
            address: "AA:BB:CC:DD:EE:FF".to_string(),
            name: "My Speaker".to_string(),
            rssi: -45,
            is_connected: false,
        };
        assert_eq!(device.address, "AA:BB:CC:DD:EE:FF");
    }

    #[test]
    fn test_disconnect_when_already_disconnected() {
        let mut manager = BluetoothManager::new(std::ptr::null_mut());
        let result = manager.disconnect();
        assert!(result.is_ok());
    }

    #[test]
    fn test_latency_ms() {
        let manager = BluetoothManager::new(std::ptr::null_mut());
        assert_eq!(manager.latency_ms(), 0); // Disconnected
    }
}
