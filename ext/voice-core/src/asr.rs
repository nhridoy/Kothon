//! TinyASR offline inference engine wrapper.
//!
//! Privacy invariant: transcribed text is never logged.

use std::path::Path;

use tinyasr::{Models, Transcription};

use crate::vad::{rms_energy, trim_silence};

/// Loaded TinyASR recognizer + Silero VAD bound to a single model file and resolved language code.
pub struct AsrEngine {
    model_id: String,
    lang_code: String,
    models: Models,
}

impl AsrEngine {
    /// Streams a `.tzf` recognizer and `silero_vad.onnx` from disk using TinyASR's memory-efficient loader.
    pub fn load(model_id: &str, asr_path: &Path, vad_path: &Path) -> Result<Self, String> {
        let mut models = Models::load_file(asr_path, vad_path)
            .map_err(|e| format!("Failed to load TinyASR model '{model_id}': {e}"))?;

        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 8))
            .unwrap_or(2);
        models.set_threads(threads);

        let langs = models.langs();
        let lang_code = resolve_lang_code(&langs, model_id)
            .ok_or_else(|| {
                format!(
                    "Model pack does not contain language '{model_id}' (available: {})",
                    langs.join(", ")
                )
            })?
            .to_string();

        Ok(Self {
            model_id: model_id.to_string(),
            lang_code,
            models,
        })
    }

    /// Returns the catalog id currently loaded in memory.
    pub fn model_id(&self) -> &str {
        &self.model_id
    }

    /// Runs TinyASR full-context decoding over 16 kHz mono PCM samples.
    /// `beam`: beam width; 1 is greedy and fastest.
    /// `phrases`: vocabulary terms used for shallow-fusion context biasing.
    pub fn transcribe(&self, pcm_16k: &[f32], beam: usize, phrases: &[String]) -> Result<String, String> {
        if pcm_16k.is_empty() || rms_energy(pcm_16k) < 0.002 {
            return Ok(String::new());
        }
        let trimmed = trim_silence(pcm_16k, 0.004, 3200);
        if trimmed.len() < 1600 {
            return Ok(String::new());
        }

        let mut tx = Transcription::new(&self.models, &self.lang_code, beam.max(1))
            .map_err(|e| format!("Failed to create transcription session: {e}"))?;
        let refs: Vec<&str> = phrases
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .take(50)
            .collect();
        if !refs.is_empty() {
            tx.set_context_phrases(&refs, tinyasr::DEFAULT_CONTEXT_SCORE);
        }

        // Feed in bounded 2-second chunks for constant working memory.
        const CHUNK_LEN: usize = 32_000;
        let mut out = String::new();
        for chunk in trimmed.chunks(CHUNK_LEN) {
            tx.push(chunk);
            drain_words(&mut tx, &mut out);
        }
        tx.finish();
        drain_words(&mut tx, &mut out);

        Ok(out.trim().to_string())
    }
}

fn drain_words(tx: &mut Transcription<'_>, out: &mut String) {
    for words in tx.by_ref() {
        for word in words {
            let t = word.text.trim();
            if t.is_empty() {
                continue;
            }
            if !out.is_empty() && !word.join {
                out.push(' ');
            }
            out.push_str(t);
        }
    }
}

fn resolve_lang_code<'a>(available: &[&'a str], requested: &str) -> Option<&'a str> {
    let req = requested.trim();
    available
        .iter()
        .copied()
        .find(|code| code.eq_ignore_ascii_case(req))
        .or_else(|| {
            available.iter().copied().find(|code| {
                code.split(['-', '_'])
                    .next()
                    .is_some_and(|base| base.eq_ignore_ascii_case(req))
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_exact_and_variant_codes() {
        let codes = ["en", "uz-Latn", "uz-Cyrl", "es"];
        assert_eq!(resolve_lang_code(&codes, "EN"), Some("en"));
        assert_eq!(resolve_lang_code(&codes, "uz"), Some("uz-Latn"));
        assert_eq!(resolve_lang_code(&codes, "uz-cyrl"), Some("uz-Cyrl"));
        assert_eq!(resolve_lang_code(&codes, "fr"), None);
    }
}
