//! Cache de audio en RAM - gestión inteligente de memoria

use std::collections::HashMap;

pub struct AudioCache {
    // Audio actual en reproducción
    current_audio: Option<Vec<u8>>,
    current_cover: Option<Vec<u8>>,
    current_lyrics: Option<String>,
    current_metadata: Option<HashMap<String, String>>,

    // Siguiente canción precargada (para seamless playback)
    preload_audio: Option<Vec<u8>>,
}

impl AudioCache {
    pub fn new() -> Self {
        Self {
            current_audio: None,
            current_cover: None,
            current_lyrics: None,
            current_metadata: None,
            preload_audio: None,
        }
    }

    // Cargar audio en RAM (desde offset específico del header)
    pub fn load_audio(&mut self, _file_path: &str, _offset: u64) -> Result<(), String> {
        // En producción:
        // 1. Abrir archivo
        // 2. Seek a offset
        // 3. Leer datos hasta siguiente offset
        // 4. Cargar en RAM

        self.current_audio = Some(vec![0; 1_400_000]); // Simulación: 1.4MB
        Ok(())
    }

    // Cargar portada en RAM
    pub fn load_cover(&mut self, _file_path: &str, _offset: u64) -> Result<(), String> {
        // Mismo proceso: seek a offset, leer, cargar en RAM
        self.current_cover = Some(vec![0; 200_000]); // Simulación: 200KB
        Ok(())
    }

    // Cargar letras en RAM
    pub fn load_lyrics(&mut self, _file_path: &str, _offset: u64) -> Result<(), String> {
        // Mismo proceso
        self.current_lyrics = Some("Lyrics text".to_string());
        Ok(())
    }

    // Cargar metadata en RAM
    pub fn load_metadata(&mut self, _file_path: &str, _offset: u64) -> Result<(), String> {
        let mut metadata = HashMap::new();
        metadata.insert("artist".to_string(), "Artist Name".to_string());
        metadata.insert("title".to_string(), "Song Title".to_string());

        self.current_metadata = Some(metadata);
        Ok(())
    }

    // Precarga siguiente audio (para seamless playback)
    pub fn preload_audio(&mut self, _file_path: &str, _offset: u64) -> Result<(), String> {
        self.preload_audio = Some(vec![0; 1_400_000]); // Siguiente canción
        Ok(())
    }

    // Limpiar canción actual cuando termina
    pub fn clear_current(&mut self) {
        // Mover preload a current
        self.current_audio = self.preload_audio.take();
        self.current_cover = None;
        self.current_lyrics = None;
        self.current_metadata = None;
    }

    // Liberar toda la memoria
    pub fn free_all(&mut self) {
        self.current_audio = None;
        self.current_cover = None;
        self.current_lyrics = None;
        self.current_metadata = None;
        self.preload_audio = None;
    }

    /// Obtener uso de memoria actual (en KB)
    pub fn memory_usage_kb(&self) -> usize {
        let mut total = 0;

        if let Some(audio) = &self.current_audio {
            total += audio.len();
        }
        if let Some(cover) = &self.current_cover {
            total += cover.len();
        }
        if let Some(lyrics) = &self.current_lyrics {
            total += lyrics.len();
        }
        if let Some(preload) = &self.preload_audio {
            total += preload.len();
        }

        total / 1024
    }
}

impl Default for AudioCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cache_lifecycle() {
        let mut cache = AudioCache::new();

        // Cargar canción 1
        assert!(cache.load_audio("song1.mmpt2", 64).is_ok());
        assert!(cache.load_cover("song1.mmpt2", 1_400_000).is_ok());

        // Precarga canción 2 mientras suena canción 1
        assert!(cache.preload_audio("song2.mmpt2", 64).is_ok());

        // Canción 1 termina, pasa a canción 2
        cache.clear_current();

        // Limpiar todo
        cache.free_all();
        assert_eq!(cache.memory_usage_kb(), 0);
    }

    #[test]
    fn test_memory_tracking() {
        let mut cache = AudioCache::new();
        cache.load_audio("song.mmpt2", 64).ok();
        cache.load_cover("song.mmpt2", 1_400_000).ok();

        let usage = cache.memory_usage_kb();
        assert!(usage > 0);
    }
}
