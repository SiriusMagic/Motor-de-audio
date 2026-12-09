//! Git-like versioning system for media files
//! Stores commits/deltas inside containers (PADDING/Void space)

use std::time::SystemTime;
use std::collections::HashMap;

/// Delta: minimal change to metadata
#[derive(Clone, Debug)]
pub struct Delta {
    pub key: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

/// Commit: snapshot with timestamp and message
#[derive(Clone, Debug)]
pub struct Commit {
    pub id: String, // SHA-like hash
    pub timestamp: u64,
    pub message: String,
    pub author: String,
    pub deltas: Vec<Delta>,
    pub parent: Option<String>,
}

impl Commit {
    pub fn new(message: &str, author: &str) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        Self {
            id: format!("{:x}", timestamp), // Simplified hash
            timestamp,
            message: message.to_string(),
            author: author.to_string(),
            deltas: Vec::new(),
            parent: None,
        }
    }

    /// Add delta to commit
    pub fn add_delta(&mut self, key: &str, old: Option<String>, new: Option<String>) {
        self.deltas.push(Delta {
            key: key.to_string(),
            old_value: old,
            new_value: new,
        });
    }

    /// Serialize commit to JSON (compact, Zstd-compressible)
    pub fn serialize(&self) -> Vec<u8> {
        let mut json = String::new();
        json.push('{');

        json.push_str(&format!(r#""id":"{}","#, self.id));
        json.push_str(&format!(r#""timestamp":{},"#, self.timestamp));
        json.push_str(&format!(r#""message":"{}","#, self.message.replace('"', r#"\""#)));
        json.push_str(&format!(r#""author":"{}","#, self.author));
        json.push_str(&format!(r#""parent":{}"#,
            self.parent.as_ref().map(|p| format!(r#""{}""#, p)).unwrap_or("null".to_string())
        ));

        json.push_str(r#","deltas":["#);
        for (i, delta) in self.deltas.iter().enumerate() {
            if i > 0 { json.push(','); }
            json.push('{');
            json.push_str(&format!(r#""key":"{}","#, delta.key));
            json.push_str(&format!(r#""old":{}"#,
                delta.old_value.as_ref().map(|v| format!(r#""{}""#, v)).unwrap_or("null".to_string())
            ));
            json.push(',');
            json.push_str(&format!(r#""new":{}"#,
                delta.new_value.as_ref().map(|v| format!(r#""{}""#, v)).unwrap_or("null".to_string())
            ));
            json.push('}');
        }
        json.push_str("]}");

        json.into_bytes()
    }
}

/// Versioned media file with commit history
pub struct VersionedMedia {
    pub path: String,
    pub commits: Vec<Commit>,
    pub current_state: HashMap<String, String>,
}

impl VersionedMedia {
    pub fn new(path: &str) -> Self {
        Self {
            path: path.to_string(),
            commits: Vec::new(),
            current_state: HashMap::new(),
        }
    }

    /// Create a commit of current state changes
    pub fn commit(&mut self, message: &str, author: &str) -> String {
        let mut commit = Commit::new(message, author);

        // Set parent
        if !self.commits.is_empty() {
            commit.parent = Some(self.commits.last().unwrap().id.clone());
        }

        // For simplicity: entire current state is the deltas
        for (key, value) in &self.current_state {
            commit.add_delta(key, None, Some(value.clone()));
        }

        let commit_id = commit.id.clone();
        self.commits.push(commit);

        commit_id
    }

    /// Get commit history
    pub fn log(&self, limit: usize) -> Vec<&Commit> {
        self.commits.iter().rev().take(limit).collect()
    }

    /// Checkout specific commit state
    pub fn checkout(&mut self, commit_id: &str) -> Result<(), String> {
        // Verify commit exists
        self.commits
            .iter()
            .find(|c| c.id == commit_id)
            .ok_or_else(|| "Commit not found".to_string())?;

        // Rebuild state at this commit
        let mut state = HashMap::new();

        for c in &self.commits {
            for delta in &c.deltas {
                if let Some(new_val) = &delta.new_value {
                    state.insert(delta.key.clone(), new_val.clone());
                } else {
                    state.remove(&delta.key);
                }
            }

            if c.id == commit_id {
                break;
            }
        }

        self.current_state = state;
        Ok(())
    }

    /// Total size of commit history (for PADDING allocation)
    pub fn history_size(&self) -> u32 {
        self.commits
            .iter()
            .map(|c| c.serialize().len() as u32)
            .sum()
    }

    /// Total number of deltas across all commits
    pub fn total_deltas(&self) -> usize {
        self.commits.iter().map(|c| c.deltas.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_commit_creation() {
        let commit = Commit::new("Initial commit", "user@example.com");
        assert!(!commit.id.is_empty());
        assert_eq!(commit.message, "Initial commit");
    }

    #[test]
    fn test_commit_serialize() {
        let commit = Commit::new("Test", "author");
        let serialized = commit.serialize();
        assert!(!serialized.is_empty());
    }

    #[test]
    fn test_versioned_media_commit() {
        let mut vm = VersionedMedia::new("test.flac");
        vm.current_state.insert("ARTIST".to_string(), "Artist Name".to_string());

        let commit_id = vm.commit("Add artist", "user");
        assert_eq!(vm.commits.len(), 1);
        assert_eq!(vm.commits[0].id, commit_id);
    }

    #[test]
    fn test_versioned_media_log() {
        let mut vm = VersionedMedia::new("test.flac");
        vm.current_state.insert("ARTIST".to_string(), "Artist".to_string());
        vm.commit("Commit 1", "user");

        vm.current_state.insert("TITLE".to_string(), "Title".to_string());
        vm.commit("Commit 2", "user");

        let log = vm.log(10);
        assert_eq!(log.len(), 2);
    }

    #[test]
    fn test_versioned_media_checkout() {
        let mut vm = VersionedMedia::new("test.flac");
        vm.current_state.insert("ARTIST".to_string(), "Artist".to_string());
        let commit1 = vm.commit("Commit 1", "user");

        vm.current_state.insert("TITLE".to_string(), "Title".to_string());
        vm.commit("Commit 2", "user");

        // Checkout first commit
        let result = vm.checkout(&commit1);
        assert!(result.is_ok());
        assert_eq!(vm.current_state.get("ARTIST"), Some(&"Artist".to_string()));
        assert_eq!(vm.current_state.get("TITLE"), None);
    }

    #[test]
    fn test_history_size() {
        let mut vm = VersionedMedia::new("test.flac");
        vm.current_state.insert("KEY".to_string(), "value".to_string());
        vm.commit("Commit 1", "user");

        let size = vm.history_size();
        assert!(size > 0);
    }
}
