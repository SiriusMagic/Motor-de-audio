//! Acceso a módulos dentro de archivo MMPT2 (via offsets en header)

pub mod indexer;
pub mod engine;

use crate::format::LyricLine;
pub use indexer::LyricsIndex;
pub use engine::{SearchEngine, SearchResult as IndexedSearchResult};

/// Resultado de acceso a lyrics
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub timestamp_ms: u32,
    pub text: String,
    pub matches: Vec<MatchSpan>,
}

#[derive(Debug, Clone)]
pub struct MatchSpan {
    pub start: usize,
    pub end: usize,
}

/// Motor para acceder a módulos dentro de MMPT2
///
/// NO busca en 3000 archivos.
/// ACCEDE directamente a módulo dentro de 1 archivo usando offset del header.
pub struct LyricsSearchEngine {
    lyrics: Vec<LyricLine>,
}

impl LyricsSearchEngine {
    /// Crear desde datos parseados (ya están dentro del archivo)
    pub fn new(lyrics: Vec<LyricLine>) -> Self {
        Self { lyrics }
    }

    /// Buscar DENTRO de las letras del archivo actual (case-insensitive, O(n) dentro del archivo)
    pub fn search(&self, query: &str) -> Vec<SearchResult> {
        let query_lower = query.to_lowercase();
        let mut results = Vec::new();

        for lyric in &self.lyrics {
            let text_lower = lyric.text.to_lowercase();
            if let Some(pos) = text_lower.find(&query_lower) {
                let match_span = MatchSpan {
                    start: pos,
                    end: pos + query_lower.len(),
                };

                results.push(SearchResult {
                    timestamp_ms: lyric.timestamp_ms,
                    text: lyric.text.clone(),
                    matches: vec![match_span],
                });
            }
        }

        results
    }

    /// Búsqueda múltiple (cualquiera de las palabras)
    pub fn search_any(&self, keywords: &[&str]) -> Vec<SearchResult> {
        let mut all_results = Vec::new();

        for keyword in keywords {
            all_results.extend(self.search(keyword));
        }

        // Remover duplicados
        all_results.sort_by_key(|r| r.timestamp_ms);
        all_results.dedup_by_key(|r| r.timestamp_ms);

        all_results
    }

    /// Búsqueda de frase exacta
    pub fn search_phrase(&self, phrase: &str) -> Vec<SearchResult> {
        self.search(phrase)
    }

    /// Búsqueda por rango de tiempo
    pub fn search_by_time_range(&self, start_ms: u32, end_ms: u32) -> Vec<SearchResult> {
        self.lyrics
            .iter()
            .filter(|lyric| lyric.timestamp_ms >= start_ms && lyric.timestamp_ms <= end_ms)
            .map(|lyric| SearchResult {
                timestamp_ms: lyric.timestamp_ms,
                text: lyric.text.clone(),
                matches: vec![],
            })
            .collect()
    }

    /// Búsqueda por línea (index)
    pub fn get_line(&self, index: usize) -> Option<SearchResult> {
        self.lyrics.get(index).map(|lyric| SearchResult {
            timestamp_ms: lyric.timestamp_ms,
            text: lyric.text.clone(),
            matches: vec![],
        })
    }

    /// Búsqueda por timestamp más cercano
    pub fn nearest_line(&self, timestamp_ms: u32) -> Option<SearchResult> {
        let mut nearest = None;
        let mut min_diff = u32::MAX;

        for lyric in &self.lyrics {
            let diff = if lyric.timestamp_ms > timestamp_ms {
                lyric.timestamp_ms - timestamp_ms
            } else {
                timestamp_ms - lyric.timestamp_ms
            };

            if diff < min_diff {
                min_diff = diff;
                nearest = Some(SearchResult {
                    timestamp_ms: lyric.timestamp_ms,
                    text: lyric.text.clone(),
                    matches: vec![],
                });
            }
        }

        nearest
    }

    /// Obtener todas las líneas
    pub fn all_lines(&self) -> Vec<SearchResult> {
        self.lyrics
            .iter()
            .map(|lyric| SearchResult {
                timestamp_ms: lyric.timestamp_ms,
                text: lyric.text.clone(),
                matches: vec![],
            })
            .collect()
    }

    /// Contar líneas
    pub fn line_count(&self) -> usize {
        self.lyrics.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_lyrics() -> Vec<LyricLine> {
        vec![
            LyricLine {
                timestamp_ms: 0,
                text: "Hello world".to_string(),
            },
            LyricLine {
                timestamp_ms: 5000,
                text: "This is a test".to_string(),
            },
            LyricLine {
                timestamp_ms: 10000,
                text: "Hello again".to_string(),
            },
            LyricLine {
                timestamp_ms: 15000,
                text: "The world is beautiful".to_string(),
            },
        ]
    }

    #[test]
    fn test_search_basic() {
        let lyrics = create_test_lyrics();
        let engine = LyricsSearchEngine::new(lyrics);

        let results = engine.search("hello");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].timestamp_ms, 0);
        assert_eq!(results[1].timestamp_ms, 10000);
    }

    #[test]
    fn test_search_case_insensitive() {
        let lyrics = create_test_lyrics();
        let engine = LyricsSearchEngine::new(lyrics);

        let results1 = engine.search("HELLO");
        let results2 = engine.search("hello");
        assert_eq!(results1.len(), results2.len());
    }

    #[test]
    fn test_search_by_time_range() {
        let lyrics = create_test_lyrics();
        let engine = LyricsSearchEngine::new(lyrics);

        let results = engine.search_by_time_range(4000, 11000);
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_nearest_line() {
        let lyrics = create_test_lyrics();
        let engine = LyricsSearchEngine::new(lyrics);

        let result = engine.nearest_line(7500).unwrap();
        // Debería ser la línea en 5000 o 10000 (5000 es más cercano)
        assert_eq!(result.timestamp_ms, 5000);
    }

    #[test]
    fn test_line_count() {
        let lyrics = create_test_lyrics();
        let engine = LyricsSearchEngine::new(lyrics);

        assert_eq!(engine.line_count(), 4);
    }
}
