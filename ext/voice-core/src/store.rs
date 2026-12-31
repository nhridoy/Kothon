//! Local transcript history and saved notes, stored on this computer only.
//!
//! Privacy invariant: the file lives inside the app data directory, never leaves
//! the device, and transcribed text is never logged.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use nsh_core::prelude::*;
use serde::{Deserialize, Serialize};

use crate::CoreError;

const MAX_TRANSCRIPTS: usize = 500;
const MAX_NOTES: usize = 500;
const MAX_TEXT_CHARS: usize = 20_000;
const MAX_VOCAB_ENTRIES: usize = 200;

/// One saved dictation transcript. Stored newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsObject)]
pub struct StoredTranscript {
    /// Stable id derived from creation time.
    pub id: u64,
    /// Transcribed text.
    pub text: String,
    /// Recording duration in milliseconds.
    pub duration_ms: u64,
    /// Delivery mechanism: `"unicode"`, `"clipboard"` or `"preview"`.
    pub method: String,
    /// Local display time (HH:MM) captured when the transcript was saved.
    pub timestamp: String,
}

/// One saved note, kept for later. Stored newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsObject)]
pub struct StoredNote {
    /// Stable id derived from creation time.
    pub id: u64,
    /// Note text.
    pub text: String,
    /// Last edit time in milliseconds since the Unix epoch.
    pub updated_at: u64,
}

/// One learned or manually added word pair. `uses` counts how often the user
/// made the same fix; pairs start applying at 2 uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsObject)]
pub struct StoredVocabEntry {
    /// Heard or mistyped phrase.
    pub from: String,
    /// Correct replacement phrase.
    pub to: String,
    /// Number of times this correction was seen or saved.
    pub uses: u32,
}

#[derive(Default, Serialize, Deserialize)]
struct StoreFile {
    #[serde(default)]
    transcripts: Vec<StoredTranscript>,
    #[serde(default)]
    notes: Vec<StoredNote>,
    #[serde(default)]
    vocabulary: Vec<StoredVocabEntry>,
}

fn store_file(dir: &Path) -> PathBuf {
    dir.join("words.json")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn fresh_id(existing: impl Iterator<Item = u64>) -> u64 {
    let mut id = now_ms().max(1);
    let mut used = existing.collect::<Vec<_>>();
    while used.contains(&id) {
        id += 1;
    }
    used.clear();
    id
}

fn read_store(dir: &Path) -> StoreFile {
    let file = store_file(dir);
    match fs::read(&file) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(store) => store,
            Err(_) => {
                // Keep a damaged file aside instead of discarding the user's data.
                let _ = fs::rename(&file, file.with_extension("broken.json"));
                StoreFile::default()
            }
        },
        Err(_) => StoreFile::default(),
    }
}

fn write_store(dir: &Path, store: &StoreFile) -> Result<(), CoreError> {
    fs::create_dir_all(dir)
        .map_err(|e| CoreError::new("STORE_ERROR", format!("Cannot create data dir: {e}")))?;
    let bytes = serde_json::to_vec_pretty(store)
        .map_err(|e| CoreError::new("STORE_ERROR", format!("Cannot encode store: {e}")))?;
    let tmp = dir.join("words.json.tmp");
    fs::write(&tmp, bytes)
        .map_err(|e| CoreError::new("STORE_ERROR", format!("Cannot write store: {e}")))?;
    fs::rename(&tmp, store_file(dir))
        .map_err(|e| CoreError::new("STORE_ERROR", format!("Cannot save store: {e}")))
}

fn check_text(text: &str) -> Result<String, CoreError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(CoreError::new("INVALID_TEXT", "Text is empty"));
    }
    let count = trimmed.chars().count();
    if count > MAX_TEXT_CHARS {
        return Err(CoreError::new(
            "INVALID_TEXT",
            format!("Text is too long (max {MAX_TEXT_CHARS} characters)"),
        ));
    }
    Ok(trimmed.to_string())
}

/// Lists saved transcripts, newest first.
pub fn list_transcripts(dir: &Path) -> Vec<StoredTranscript> {
    read_store(dir).transcripts
}

/// Appends a transcript, keeping the newest [`MAX_TRANSCRIPTS`] entries.
pub fn save_transcript(
    dir: &Path,
    text: &str,
    duration_ms: u64,
    method: &str,
    timestamp: &str,
) -> Result<StoredTranscript, CoreError> {
    let text = check_text(text)?;
    let mut store = read_store(dir);
    let id = fresh_id(store.transcripts.iter().map(|t| t.id));
    let item = StoredTranscript {
        id,
        text,
        duration_ms,
        method: match method {
            "unicode" | "clipboard" | "preview" => method.to_string(),
            _ => "preview".to_string(),
        },
        timestamp: timestamp.chars().take(32).collect(),
    };
    store.transcripts.insert(0, item.clone());
    store.transcripts.truncate(MAX_TRANSCRIPTS);
    write_store(dir, &store)?;
    Ok(item)
}

/// Replaces the text of a saved transcript.
pub fn update_transcript(dir: &Path, id: u64, text: &str) -> Result<(), CoreError> {
    let text = check_text(text)?;
    let mut store = read_store(dir);
    let item = store
        .transcripts
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or_else(|| CoreError::new("NOT_FOUND", "Transcript not found"))?;
    item.text = text;
    write_store(dir, &store)
}

/// Deletes one saved transcript.
pub fn delete_transcript(dir: &Path, id: u64) -> Result<(), CoreError> {
    let mut store = read_store(dir);
    let before = store.transcripts.len();
    store.transcripts.retain(|t| t.id != id);
    if store.transcripts.len() == before {
        return Err(CoreError::new("NOT_FOUND", "Transcript not found"));
    }
    write_store(dir, &store)
}

/// Deletes every saved transcript.
pub fn clear_transcripts(dir: &Path) -> Result<(), CoreError> {
    let mut store = read_store(dir);
    store.transcripts.clear();
    write_store(dir, &store)
}

fn check_vocab_phrase(text: &str) -> Result<String, CoreError> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(CoreError::new("INVALID_TEXT", "Word or phrase is empty"));
    }
    if trimmed.chars().count() > 80 {
        return Err(CoreError::new("INVALID_TEXT", "Word or phrase is too long (max 80 characters)"));
    }
    Ok(trimmed.to_string())
}

/// Lists learned and custom vocabulary pairs.
pub fn list_vocabulary(dir: &Path) -> Vec<StoredVocabEntry> {
    read_store(dir).vocabulary
}

fn add_vocab_entry(dir: &Path, from: &str, to: &str, immediate: bool) -> Result<Vec<StoredVocabEntry>, CoreError> {
    let from = check_vocab_phrase(from)?;
    let to = check_vocab_phrase(to)?;
    if from.eq_ignore_ascii_case(&to) {
        return Ok(list_vocabulary(dir));
    }
    let mut store = read_store(dir);
    if let Some(entry) = store
        .vocabulary
        .iter_mut()
        .find(|e| e.from.eq_ignore_ascii_case(&from))
    {
        entry.to = to;
        entry.uses = if immediate {
            entry.uses.saturating_add(1).max(2)
        } else {
            entry.uses.saturating_add(1)
        };
    } else {
        store.vocabulary.push(StoredVocabEntry {
            from,
            to,
            uses: if immediate { 2 } else { 1 },
        });
        if store.vocabulary.len() > MAX_VOCAB_ENTRIES {
            let extra = store.vocabulary.len() - MAX_VOCAB_ENTRIES;
            store.vocabulary.drain(..extra);
        }
    }
    write_store(dir, &store)?;
    Ok(store.vocabulary)
}

/// Adds or updates a vocabulary pair. `immediate` makes it apply on the next dictation.
pub fn add_vocabulary(dir: &Path, from: &str, to: &str, immediate: bool) -> Result<Vec<StoredVocabEntry>, CoreError> {
    add_vocab_entry(dir, from, to, immediate)
}

fn word_cores(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|tok| {
            let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '_' && c != '-');
            trimmed.to_lowercase()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Learns a single-word correction from an edited transcript. The pair starts
/// applying after the same correction is seen a second time.
pub fn learn_correction(dir: &Path, original: &str, corrected: &str) -> Result<Vec<StoredVocabEntry>, CoreError> {
    let old_words = word_cores(original);
    let new_words = word_cores(corrected);
    if old_words.len() != new_words.len() || old_words.is_empty() || old_words == new_words {
        return Ok(list_vocabulary(dir));
    }
    let changed: Vec<usize> = old_words
        .iter()
        .zip(new_words.iter())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| i)
        .collect();
    if changed.len() != 1 {
        return Ok(list_vocabulary(dir));
    }
    let idx = changed[0];
    let from = original
        .split_whitespace()
        .map(|tok| tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '_' && c != '-'))
        .filter(|s| !s.is_empty())
        .nth(idx)
        .unwrap_or("");
    let to = corrected
        .split_whitespace()
        .map(|tok| tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != '_' && c != '-'))
        .filter(|s| !s.is_empty())
        .nth(idx)
        .unwrap_or("");
    if from.eq_ignore_ascii_case(to) {
        return Ok(list_vocabulary(dir));
    }
    add_vocab_entry(dir, from, to, false)
}

/// Deletes one vocabulary pair by its heard phrase.
pub fn delete_vocabulary(dir: &Path, from: &str) -> Result<Vec<StoredVocabEntry>, CoreError> {
    let from = from.trim();
    let mut store = read_store(dir);
    let before = store.vocabulary.len();
    store.vocabulary.retain(|e| !e.from.eq_ignore_ascii_case(from));
    if store.vocabulary.len() == before {
        return Err(CoreError::new("NOT_FOUND", "Vocabulary entry not found"));
    }
    write_store(dir, &store)?;
    Ok(store.vocabulary)
}

/// Lists saved notes, newest first.
pub fn list_notes(dir: &Path) -> Vec<StoredNote> {
    read_store(dir).notes
}

/// Creates a note when `id` is `None`, else replaces the text of that note.
pub fn save_note(dir: &Path, text: &str, id: Option<u64>) -> Result<StoredNote, CoreError> {
    let text = check_text(text)?;
    let mut store = read_store(dir);
    let now = now_ms();
    if let Some(id) = id {
        let note = store
            .notes
            .iter_mut()
            .find(|n| n.id == id)
            .ok_or_else(|| CoreError::new("NOT_FOUND", "Note not found"))?;
        note.text = text;
        note.updated_at = now;
        let updated = note.clone();
        write_store(dir, &store)?;
        return Ok(updated);
    }
    let id = fresh_id(store.notes.iter().map(|n| n.id));
    let note = StoredNote {
        id,
        text,
        updated_at: now,
    };
    store.notes.insert(0, note.clone());
    store.notes.truncate(MAX_NOTES);
    write_store(dir, &store)?;
    Ok(note)
}

/// Deletes one saved note.
pub fn delete_note(dir: &Path, id: u64) -> Result<(), CoreError> {
    let mut store = read_store(dir);
    let before = store.notes.len();
    store.notes.retain(|n| n.id != id);
    if store.notes.len() == before {
        return Err(CoreError::new("NOT_FOUND", "Note not found"));
    }
    write_store(dir, &store)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "kotovox-store-{tag}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn transcripts_persist_edit_and_delete() {
        let dir = temp_dir("transcripts");
        let saved = save_transcript(&dir, " hello world ", 1200, "unicode", "10:30").unwrap();
        assert_eq!(saved.text, "hello world");
        let listed = list_transcripts(&dir);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].duration_ms, 1200);

        update_transcript(&dir, saved.id, "edited text").unwrap();
        assert_eq!(list_transcripts(&dir)[0].text, "edited text");

        clear_transcripts(&dir).unwrap();
        assert!(list_transcripts(&dir).is_empty());

        save_transcript(&dir, "one", 1, "preview", "10:31").unwrap();
        let id = list_transcripts(&dir)[0].id;
        delete_transcript(&dir, id).unwrap();
        assert!(list_transcripts(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn notes_create_update_delete() {
        let dir = temp_dir("notes");
        let note = save_note(&dir, "first note", None).unwrap();
        assert_eq!(list_notes(&dir).len(), 1);
        let updated = save_note(&dir, "changed", Some(note.id)).unwrap();
        assert_eq!(updated.text, "changed");
        assert_eq!(list_notes(&dir)[0].id, note.id);
        delete_note(&dir, note.id).unwrap();
        assert!(list_notes(&dir).is_empty());
        assert!(save_note(&dir, "   ", None).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_file_is_set_aside() {
        let dir = temp_dir("broken");
        fs::create_dir_all(&dir).unwrap();
        fs::write(store_file(&dir), b"{ not json").unwrap();
        assert!(list_transcripts(&dir).is_empty());
        assert!(dir.join("words.broken.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn vocabulary_learns_twice_and_deletes() {
        let dir = temp_dir("vocab");
        let first = learn_correction(&dir, "open koto box", "open koto vox").unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].uses, 1);
        let second = learn_correction(&dir, "open koto box", "open koto vox").unwrap();
        assert_eq!(second[0].uses, 2);
        assert_eq!(second[0].to, "vox");
        let manual = add_vocabulary(&dir, "koto vox", "KotoVox", true).unwrap();
        assert_eq!(manual.len(), 2);
        let left = delete_vocabulary(&dir, "box").unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].from, "koto vox");
        assert!(delete_vocabulary(&dir, "nope").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
