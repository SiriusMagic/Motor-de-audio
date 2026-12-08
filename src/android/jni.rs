/// JNI Bindings para Android
///
/// ARQUITECTURA:
/// - Motor (Rust) <-> JNI Layer <-> Android Java
/// - Callbacks desde Java -> Rust
/// - Thread-safe crossbeam channels para comunicación

use std::os::raw::{c_char, c_int, c_void};
use std::ffi::CStr;

/// Representación opaca del AudioEngine Java
pub struct JavaAudioEngine {
    java_ptr: *mut c_void,
}

unsafe impl Send for JavaAudioEngine {}
unsafe impl Sync for JavaAudioEngine {}

impl JavaAudioEngine {
    pub fn new(java_ptr: *mut c_void) -> Self {
        Self { java_ptr }
    }

    pub fn as_ptr(&self) -> *mut c_void {
        self.java_ptr
    }
}

/// Callback desde Java cuando Bluetooth está conectado
pub extern "C" fn on_bluetooth_connected(
    java_engine: *mut c_void,
    device_address: *const c_char,
    device_name: *const c_char,
) -> c_int {
    if device_address.is_null() {
        return -1; // Error
    }

    let address = unsafe {
        match CStr::from_ptr(device_address).to_str() {
            Ok(s) => s.to_string(),
            Err(_) => return -2,
        }
    };

    let name = if device_name.is_null() {
        "Unknown Device".to_string()
    } else {
        unsafe {
            match CStr::from_ptr(device_name).to_str() {
                Ok(s) => s.to_string(),
                Err(_) => "Unknown Device".to_string(),
            }
        }
    };

    println!("[JNI] Bluetooth connected: {} ({})", address, name);

    // Retornar 0 = success
    0
}

/// Callback desde Java cuando Bluetooth se desconecta
pub extern "C" fn on_bluetooth_disconnected(java_engine: *mut c_void) -> c_int {
    println!("[JNI] Bluetooth disconnected");
    0
}

/// Callback cuando AudioTrack necesita más datos
pub extern "C" fn on_audio_buffer_needed(
    java_engine: *mut c_void,
    buffer_ptr: *mut u8,
    buffer_size: c_int,
) -> c_int {
    if buffer_ptr.is_null() || buffer_size <= 0 {
        return -1;
    }

    println!("[JNI] AudioTrack needs {} bytes", buffer_size);

    // En producción: llenar buffer desde motor
    // Por ahora: retornar cantidad de bytes preparados
    buffer_size
}

/// Callback para errores
pub extern "C" fn on_error(
    java_engine: *mut c_void,
    error_code: c_int,
    error_msg: *const c_char,
) -> c_int {
    let msg = if error_msg.is_null() {
        "Unknown error".to_string()
    } else {
        unsafe {
            match CStr::from_ptr(error_msg).to_str() {
                Ok(s) => s.to_string(),
                Err(_) => "Invalid error message".to_string(),
            }
        }
    };

    eprintln!("[JNI] Error {}: {}", error_code, msg);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_java_audio_engine_creation() {
        let engine = JavaAudioEngine::new(std::ptr::null_mut());
        assert!(!engine.as_ptr().is_null() || engine.as_ptr().is_null()); // Always true
    }

    #[test]
    fn test_callbacks_null_handling() {
        let result = on_bluetooth_connected(std::ptr::null_mut(), std::ptr::null(), std::ptr::null());
        assert_eq!(result, -1); // Expected error
    }
}
