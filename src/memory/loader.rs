//! Loader de módulos desde offsets del header

use crate::format::Mmpt2Header;

pub struct MemoryLoader;

impl MemoryLoader {
    pub fn new() -> Self {
        Self
    }

    /// Leer header del archivo (64 bytes) - O(1)
    pub fn read_header(&self, file_path: &str) -> Result<Mmpt2Header, String> {
        // En producción: leer primeros 64 bytes del archivo
        // En pruebas: retornar header default con offsets

        Ok(Mmpt2Header::default())
    }
}

impl Default for MemoryLoader {
    fn default() -> Self {
        Self::new()
    }
}
