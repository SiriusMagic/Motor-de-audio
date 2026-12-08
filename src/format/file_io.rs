use std::fs::{File, OpenOptions};
use std::io::{Read, Write, Seek, SeekFrom};
use crate::format::mmpt2::Mmpt2Header;
use crate::format::modules::{CoverModule, LyricsModule, MetadataModule};

/// Writer para archivos MMPT2
pub struct Mmpt2Writer {
    file: File,
    header: Mmpt2Header,
}

impl Mmpt2Writer {
    /// Crear archivo MMPT2 nuevo
    pub fn create(path: &str, header: Mmpt2Header) -> Result<Self, String> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
            .map_err(|e| format!("Failed to create file: {}", e))?;

        Ok(Self { file, header })
    }

    /// Escribir header (64 bytes)
    pub fn write_header(&mut self) -> Result<(), String> {
        self.header.write_to(&mut self.file)
            .map_err(|_| "Failed to write header".to_string())
    }

    /// Escribir datos de audio
    pub fn write_audio(&mut self, audio_data: &[u8]) -> Result<u64, String> {
        let offset = self.file.seek(SeekFrom::Current(0))
            .map_err(|e| format!("Failed to get position: {}", e))?;
        self.file.write_all(audio_data)
            .map_err(|e| format!("Failed to write audio: {}", e))?;
        Ok(offset)
    }

    /// Escribir módulo de cover
    pub fn write_cover(&mut self, cover: &CoverModule) -> Result<u64, String> {
        let offset = self.file.seek(SeekFrom::Current(0))
            .map_err(|e| format!("Failed to get position: {}", e))?;
        cover.write_to(&mut self.file)
            .map_err(|_| "Failed to write cover".to_string())?;
        Ok(offset)
    }

    /// Escribir módulo de letras
    pub fn write_lyrics(&mut self, lyrics: &LyricsModule) -> Result<u64, String> {
        let offset = self.file.seek(SeekFrom::Current(0))
            .map_err(|e| format!("Failed to get position: {}", e))?;
        lyrics.write_to(&mut self.file)
            .map_err(|_| "Failed to write lyrics".to_string())?;
        Ok(offset)
    }

    /// Escribir módulo de metadata
    pub fn write_metadata(&mut self, metadata: &MetadataModule) -> Result<u64, String> {
        let offset = self.file.seek(SeekFrom::Current(0))
            .map_err(|e| format!("Failed to get position: {}", e))?;
        metadata.write_to(&mut self.file)
            .map_err(|_| "Failed to write metadata".to_string())?;
        Ok(offset)
    }

    /// Finalizar archivo (reescribir header con offsets actualizados)
    pub fn finalize(&mut self) -> Result<(), String> {
        self.file.seek(SeekFrom::Start(0))
            .map_err(|e| format!("Failed to seek: {}", e))?;
        self.header.write_to(&mut self.file)
            .map_err(|_| "Failed to write header".to_string())
    }
}

/// Reader para archivos MMPT2
pub struct Mmpt2Reader {
    file: File,
}

impl Mmpt2Reader {
    /// Abrir archivo MMPT2 existente
    pub fn open(path: &str) -> Result<Self, String> {
        let file = File::open(path)
            .map_err(|e| format!("Failed to open file: {}", e))?;
        Ok(Self { file })
    }

    /// Leer header (64 bytes)
    pub fn read_header(&mut self) -> Result<Mmpt2Header, String> {
        Mmpt2Header::read_from(&mut self.file)
            .map_err(|_| "Failed to read header".to_string())
    }

    /// Leer datos de audio
    pub fn read_audio(&mut self, offset: u64, size: usize) -> Result<Vec<u8>, String> {
        self.file.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("Failed to seek: {}", e))?;
        let mut buffer = vec![0u8; size];
        self.file.read_exact(&mut buffer)
            .map_err(|e| format!("Failed to read audio: {}", e))?;
        Ok(buffer)
    }

    /// Leer módulo de cover
    pub fn read_cover(&mut self, offset: u64) -> Result<CoverModule, String> {
        self.file.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("Failed to seek: {}", e))?;
        CoverModule::read_from(&mut self.file)
            .map_err(|_| "Failed to read cover".to_string())
    }

    /// Leer módulo de letras
    pub fn read_lyrics(&mut self, offset: u64) -> Result<LyricsModule, String> {
        self.file.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("Failed to seek: {}", e))?;
        LyricsModule::read_from(&mut self.file)
            .map_err(|_| "Failed to read lyrics".to_string())
    }

    /// Leer módulo de metadata
    pub fn read_metadata(&mut self, offset: u64) -> Result<MetadataModule, String> {
        self.file.seek(SeekFrom::Start(offset))
            .map_err(|e| format!("Failed to seek: {}", e))?;
        MetadataModule::read_from(&mut self.file)
            .map_err(|_| "Failed to read metadata".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_mmpt2_io() {
        let path = "/tmp/test_mmpt2_io.mmpt2";
        let header = Mmpt2Header::new();
        let result = Mmpt2Writer::create(path, header);
        assert!(result.is_ok(), "Failed to create writer");
        let _ = fs::remove_file(path);
    }
}
