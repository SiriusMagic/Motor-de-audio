use std::collections::HashMap;
use crate::format::modules::LyricLine;

/// Índice inverso: palabra -> (archivo, lista de timestamps)
#[derive(Debug, Clone)]
pub struct LyricsIndex {
    pub word_map: HashMap<String, Vec<IndexEntry>>,
    pub file_id: String,
}

#[derive(Debug, Clone)]
pub struct IndexEntry {
    pub timestamp_ms: u32,
    pub line_number: usize,
}

impl LyricsIndex {
    pub fn new(file_id: String) -> Self {
        Self {
            word_map: HashMap::new(),
            file_id,
        }
    }

    /// Indexa líneas de letras completas
    pub fn index_lyrics(&mut self, lyrics: &[LyricLine]) {
        for (line_num, lyric_line) in lyrics.iter().enumerate() {
            let words = self.tokenize(&lyric_line.text);
            for word in words {
                self.word_map
                    .entry(word)
                    .or_insert_with(Vec::new)
                    .push(IndexEntry {
                        timestamp_ms: lyric_line.timestamp_ms,
                        line_number: line_num,
                    });
            }
        }
    }

    /// Tokeniza texto: minúsculas, sin puntuación, split por espacios
    fn tokenize(&self, text: &str) -> Vec<String> {
        text.to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty() && w.len() > 1) // Excluir palabras de 1 letra
            .map(|w| w.to_string())
            .collect()
    }

    /// Búsqueda exacta: palabra completa
    pub fn find_word(&self, word: &str) -> Vec<(u32, usize)> {
        let normalized = word.to_lowercase();
        self.word_map
            .get(&normalized)
            .map(|entries| {
                entries
                    .iter()
                    .map(|e| (e.timestamp_ms, e.line_number))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Búsqueda multi-palabra: AND (todas deben estar presentes)
    pub fn find_phrase(&self, phrase: &str) -> Vec<(u32, usize)> {
        let words: Vec<String> = self.tokenize(phrase);
        if words.is_empty() {
            return vec![];
        }

        // Obtener resultados de la primera palabra
        let mut results = self
            .find_word(&words[0])
            .into_iter()
            .collect::<Vec<_>>();

        // Intersectar con las demás palabras
        for word in &words[1..] {
            let word_results = self.find_word(word);
            results.retain(|r| word_results.contains(r));
        }

        results
    }

    /// Búsqueda prefix: "lov" encuentra "love", "lovely", etc.
    pub fn find_prefix(&self, prefix: &str) -> Vec<(u32, usize)> {
        let normalized = prefix.to_lowercase();
        let mut results = vec![];

        for (word, entries) in &self.word_map {
            if word.starts_with(&normalized) {
                for entry in entries {
                    results.push((entry.timestamp_ms, entry.line_number));
                }
            }
        }

        results.sort_by_key(|r| r.0); // Sort by timestamp
        results
    }

    /// Memoria consumida por el índice (KB)
    pub fn memory_usage_kb(&self) -> usize {
        let mut bytes = 0;

        // word_map overhead
        bytes += std::mem::size_of::<HashMap<String, Vec<IndexEntry>>>();

        // Contenido
        for (word, entries) in &self.word_map {
            bytes += word.len(); // Palabra
            bytes += std::mem::size_of_val(word);
            bytes += entries.len() * std::mem::size_of::<IndexEntry>();
        }

        (bytes + 512) / 1024 // Dividir por 1024 y redondear
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_basic() {
        let index = LyricsIndex::new("test.mmpt2".to_string());
        let tokens = index.tokenize("Hello, World! How are you?");
        assert!(tokens.contains(&"hello".to_string()));
        assert!(tokens.contains(&"world".to_string()));
        assert!(!tokens.contains(&"".to_string()));
    }

    #[test]
    fn test_index_lyrics() {
        let mut index = LyricsIndex::new("test.mmpt2".to_string());
        let lyrics = vec![
            LyricLine {
                timestamp_ms: 0,
                text: "Love is in the air".to_string(),
            },
            LyricLine {
                timestamp_ms: 3000,
                text: "Love me like you do".to_string(),
            },
        ];

        index.index_lyrics(&lyrics);

        let results = index.find_word("love");
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].0, 0); // Primera ocurrencia
        assert_eq!(results[1].0, 3000); // Segunda ocurrencia
    }

    #[test]
    fn test_find_phrase() {
        let mut index = LyricsIndex::new("test.mmpt2".to_string());
        let lyrics = vec![
            LyricLine {
                timestamp_ms: 0,
                text: "Love is in the air".to_string(),
            },
            LyricLine {
                timestamp_ms: 3000,
                text: "In the beginning".to_string(),
            },
        ];

        index.index_lyrics(&lyrics);

        let results = index.find_phrase("love is");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, 0);
    }

    #[test]
    fn test_find_prefix() {
        let mut index = LyricsIndex::new("test.mmpt2".to_string());
        let lyrics = vec![
            LyricLine {
                timestamp_ms: 0,
                text: "Love lovely lover".to_string(),
            },
            LyricLine {
                timestamp_ms: 3000,
                text: "Let me know".to_string(),
            },
        ];

        index.index_lyrics(&lyrics);

        let results = index.find_prefix("lov");
        assert!(results.len() >= 2); // love, lovely, lover
    }

    #[test]
    fn test_memory_usage() {
        let mut index = LyricsIndex::new("test.mmpt2".to_string());
        let lyrics = vec![LyricLine {
            timestamp_ms: 0,
            text: "Test content here".to_string(),
        }];

        index.index_lyrics(&lyrics);
        let kb = index.memory_usage_kb();
        // Solo verificar que calcula sin panic
        assert!(kb >= 0);
    }
}
