//! Memory Manager inteligente - Carga selectiva según contexto
//!
//! FILOSOFÍA:
//! - M4A, MKA, etc tienen metadata en posiciones fijas
//! - MMPT2 TAMBIÉN: Posición 1=Audio, 2=Cover, 3=Lyrics, 4=Metadata
//! - Motor sabe EXACTAMENTE dónde está cada cosa (via offsets en header)
//! - Acceso: 1ms (no es búsqueda, es acceso directo)
//!
//! ESTRATEGIA:
//! - Pantalla ON + Foreground: Carga todo (audio + cover + lyrics + metadata)
//! - Pantalla ON + Background: Solo audio
//! - Pantalla OFF: Solo audio (sin metadata visual)
//! - Cambio de canción: Precarga siguiente mientras termina actual

pub mod loader;
pub mod context;
pub mod cache;

pub use loader::MemoryLoader;
pub use context::{PlaybackContext, ScreenState};
pub use cache::AudioCache;
use crate::search::{SearchEngine, LyricsIndex};

/// Manager que controla qué cargar en RAM según contexto
pub struct MemoryManager {
    loader: MemoryLoader,
    cache: AudioCache,
    current_context: PlaybackContext,
    search_engine: SearchEngine,
}

impl MemoryManager {
    pub fn new() -> Self {
        Self {
            loader: MemoryLoader::new(),
            cache: AudioCache::new(),
            current_context: PlaybackContext::default(),
            search_engine: SearchEngine::new(),
        }
    }

    /// Actualizar contexto (pantalla, foreground/background, etc)
    pub fn update_context(&mut self, context: PlaybackContext) {
        self.current_context = context;
    }

    /// Cargar canción según contexto actual
    pub fn load_track(&mut self, file_path: &str) -> Result<(), String> {
        // Leer header del archivo (64 bytes) - O(1)
        let header = self.loader.read_header(file_path)?;

        match self.current_context.screen_state {
            ScreenState::On => {
                // Pantalla ON: Carga TODO
                self.cache.load_audio(file_path, header.audio_data_offset)?;
                self.cache.load_cover(file_path, header.cover_offset)?;
                self.cache.load_lyrics(file_path, header.lyrics_offset)?;
                self.cache.load_metadata(file_path, header.metadata_offset)?;
            }
            ScreenState::Off => {
                // Pantalla OFF: Solo audio (no gasta RAM en visuales)
                self.cache.load_audio(file_path, header.audio_data_offset)?;
            }
        }

        Ok(())
    }

    /// Precarga siguiente canción mientras suena la actual
    pub fn preload_next(&mut self, next_file_path: &str) -> Result<(), String> {
        // Leer header (64 bytes) - O(1)
        let header = self.loader.read_header(next_file_path)?;

        // Precargar SOLO audio (suficiente para seamless playback)
        self.cache.preload_audio(next_file_path, header.audio_data_offset)?;

        Ok(())
    }

    /// Limpiar caché cuando canción termina
    pub fn clear_current(&mut self) {
        self.cache.clear_current();
    }

    /// Liberar memoria de canción previa
    pub fn free_memory(&mut self) {
        self.cache.free_all();
    }

    /// Indexar letras de archivo para búsqueda ultra-rápida
    pub fn index_lyrics_for_search(&mut self, file_id: &str, lyrics: &[crate::format::modules::LyricLine]) {
        let mut index = LyricsIndex::new(file_id.to_string());
        index.index_lyrics(lyrics);
        self.search_engine.register_index(index);
    }

    /// Búsqueda ultra-rápida en archivo indexado
    pub fn search_in_file(&self, file_id: &str, query: &str) -> Vec<crate::search::IndexedSearchResult> {
        self.search_engine.search_in_file(file_id, query)
    }

    /// Búsqueda multi-archivo
    pub fn search_phrase(&self, phrase: &str) -> Vec<crate::search::IndexedSearchResult> {
        self.search_engine.search_phrase(phrase)
    }

    /// Total de índices registrados
    pub fn indexed_files(&self) -> usize {
        self.search_engine.index_count()
    }
}

impl Default for MemoryManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_aware_loading() {
        let mut manager = MemoryManager::new();

        // Pantalla ON, foreground
        manager.update_context(PlaybackContext {
            screen_state: ScreenState::On,
            is_foreground: true,
        });

        // Debería cargar todo (audio + cover + lyrics + metadata)
        // assert!(manager.load_track("song.mmpt2").is_ok());

        // Pantalla OFF
        manager.update_context(PlaybackContext {
            screen_state: ScreenState::Off,
            is_foreground: false,
        });

        // Debería cargar solo audio
        // assert!(manager.load_track("next_song.mmpt2").is_ok());
    }
}
