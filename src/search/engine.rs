use std::collections::HashMap;
use crate::search::indexer::LyricsIndex;

/// Motor de búsqueda ultra-rápido basado en índices
#[derive(Debug)]
pub struct SearchEngine {
    indexes: HashMap<String, LyricsIndex>,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub file_id: String,
    pub timestamp_ms: u32,
    pub line_number: usize,
}

impl SearchEngine {
    pub fn new() -> Self {
        Self {
            indexes: HashMap::new(),
        }
    }

    /// Registra índice de un archivo
    pub fn register_index(&mut self, index: LyricsIndex) {
        self.indexes.insert(index.file_id.clone(), index);
    }

    /// Búsqueda de palabra exacta en todos los archivos indexados
    pub fn search_word(&self, word: &str) -> Vec<SearchResult> {
        let mut results = vec![];

        for (_file_id, index) in &self.indexes {
            let matches = index.find_word(word);
            for (timestamp_ms, line_number) in matches {
                results.push(SearchResult {
                    file_id: index.file_id.clone(),
                    timestamp_ms,
                    line_number,
                });
            }
        }

        results.sort_by_key(|r| (r.file_id.clone(), r.timestamp_ms));
        results
    }

    /// Búsqueda de frase (AND de palabras) en todos los archivos
    pub fn search_phrase(&self, phrase: &str) -> Vec<SearchResult> {
        let mut results = vec![];

        for (_file_id, index) in &self.indexes {
            let matches = index.find_phrase(phrase);
            for (timestamp_ms, line_number) in matches {
                results.push(SearchResult {
                    file_id: index.file_id.clone(),
                    timestamp_ms,
                    line_number,
                });
            }
        }

        results.sort_by_key(|r| (r.file_id.clone(), r.timestamp_ms));
        results
    }

    /// Búsqueda prefix (autocompletar) en todos los archivos
    pub fn search_prefix(&self, prefix: &str) -> Vec<SearchResult> {
        let mut results = vec![];

        for (_file_id, index) in &self.indexes {
            let matches = index.find_prefix(prefix);
            for (timestamp_ms, line_number) in matches {
                results.push(SearchResult {
                    file_id: index.file_id.clone(),
                    timestamp_ms,
                    line_number,
                });
            }
        }

        results.sort_by_key(|r| (r.file_id.clone(), r.timestamp_ms));
        results
    }

    /// Búsqueda en un archivo específico
    pub fn search_in_file(&self, file_id: &str, query: &str) -> Vec<SearchResult> {
        if let Some(index) = self.indexes.get(file_id) {
            index
                .find_phrase(query)
                .iter()
                .map(|(timestamp_ms, line_number)| SearchResult {
                    file_id: file_id.to_string(),
                    timestamp_ms: *timestamp_ms,
                    line_number: *line_number,
                })
                .collect()
        } else {
            vec![]
        }
    }

    /// Total de índices registrados
    pub fn index_count(&self) -> usize {
        self.indexes.len()
    }

    /// Memoria consumida por todos los índices (KB)
    pub fn total_memory_kb(&self) -> usize {
        self.indexes
            .values()
            .map(|idx| idx.memory_usage_kb())
            .sum()
    }
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::modules::LyricLine;

    #[test]
    fn test_search_word_multiple_files() {
        let mut engine = SearchEngine::new();

        // Archivo 1
        let mut idx1 = LyricsIndex::new("song1.mmpt2".to_string());
        idx1.index_lyrics(&vec![
            LyricLine {
                timestamp_ms: 0,
                text: "Love is a feeling".to_string(),
            },
        ]);
        engine.register_index(idx1);

        // Archivo 2
        let mut idx2 = LyricsIndex::new("song2.mmpt2".to_string());
        idx2.index_lyrics(&vec![
            LyricLine {
                timestamp_ms: 5000,
                text: "Love me tender".to_string(),
            },
        ]);
        engine.register_index(idx2);

        let results = engine.search_word("love");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].file_id, "song1.mmpt2");
        assert_eq!(results[1].file_id, "song2.mmpt2");
    }

    #[test]
    fn test_search_in_file() {
        let mut engine = SearchEngine::new();

        let mut idx = LyricsIndex::new("test.mmpt2".to_string());
        idx.index_lyrics(&vec![
            LyricLine {
                timestamp_ms: 0,
                text: "Love is good".to_string(),
            },
            LyricLine {
                timestamp_ms: 3000,
                text: "Love is life".to_string(),
            },
        ]);
        engine.register_index(idx);

        let results = engine.search_in_file("test.mmpt2", "love");
        assert_eq!(results.len(), 2);
    }

    #[test]
    fn test_total_memory() {
        let mut engine = SearchEngine::new();

        let mut idx = LyricsIndex::new("test.mmpt2".to_string());
        idx.index_lyrics(&vec![LyricLine {
            timestamp_ms: 0,
            text: "Test content".to_string(),
        }]);
        engine.register_index(idx);

        let mem = engine.total_memory_kb();
        assert!(mem >= 0); // Solo verificar que calcula sin panic
    }
}
