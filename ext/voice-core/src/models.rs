//! Secure model pack catalog, streaming download, SHA-256 verification, and atomic install.
//!
//! Security rules (Section 3.3):
//! - Strict allowlist for `id` (`^[a-z0-9_-]{2,16}$`) and `filename` (no slashes or `..`).
//! - HTTPS-only URLs with strict TLS certificate verification.
//! - Hard 100 MiB download ceiling per compressed pack and 256 MiB decompressed ceiling.
//! - Streaming write to temp file inside app data dir, SHA-256 check, atomic rename.
//! - Immediate deletion of temp files on failure or cancellation.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

/// Maximum allowed compressed download size per pack (100 MiB).
pub const MAX_COMPRESSED_BYTES: u64 = 100 * 1024 * 1024;
/// Maximum allowed decompressed size per pack (256 MiB, zip-bomb protection).
pub const MAX_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;
/// Maximum accepted URL length and redirect hops.
const MAX_URL_LEN: usize = 4096;
const MAX_REDIRECTS: usize = 6;

const CATALOG_JSON: &str = include_str!("../../../src/data/models.json");

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CatalogAsset {
    pub id: String,
    pub filename: String,
    pub size_bytes: u64,
    pub url: String,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub native_name: String,
    pub filename: String,
    pub size_bytes: u64,
    pub url: String,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ModelCatalog {
    pub version: u32,
    pub updated_at: String,
    pub vad: Option<CatalogAsset>,
    pub lid: Option<CatalogAsset>,
    pub models: Vec<CatalogEntry>,
}

impl ModelCatalog {
    /// Loads and validates the bundled `src/data/models.json` catalog.
    pub fn load() -> Result<Self, String> {
        let catalog: Self = serde_json::from_str(CATALOG_JSON)
            .map_err(|e| format!("Failed to parse bundled models.json: {e}"))?;
        let mut ids = HashSet::new();
        if let Some(vad) = &catalog.vad {
            validate_id(&vad.id)?;
            validate_filename(&vad.filename)?;
            validate_https_url(&vad.url)?;
            validate_sha256(vad.sha256.as_deref())?;
            validate_size(vad.size_bytes)?;
        }
        if let Some(lid) = &catalog.lid {
            validate_id(&lid.id)?;
            validate_filename(&lid.filename)?;
            validate_https_url(&lid.url)?;
            validate_sha256(lid.sha256.as_deref())?;
            validate_size(lid.size_bytes)?;
        }
        for entry in &catalog.models {
            validate_id(&entry.id)?;
            if !ids.insert(entry.id.as_str()) {
                return Err(format!("Duplicate model id in catalog: '{}'", entry.id));
            }
            validate_filename(&entry.filename)?;
            validate_https_url(&entry.url)?;
            validate_sha256(entry.sha256.as_deref())?;
            validate_size(entry.size_bytes)?;
        }
        Ok(catalog)
    }

    pub fn find(&self, id: &str) -> Option<&CatalogEntry> {
        self.models.iter().find(|m| m.id == id)
    }
}

/// Validates model id against `/^[a-z0-9_-]{2,16}$/`.
pub fn validate_id(id: &str) -> Result<(), String> {
    let len = id.len();
    if !(2..=16).contains(&len) {
        return Err(format!("Invalid model id length: '{id}'"));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        return Err(format!("Invalid model id characters: '{id}'"));
    }
    Ok(())
}

/// Validates model filename contains no path separators or `..` traversal.
pub fn validate_filename(filename: &str) -> Result<(), String> {
    if filename.is_empty()
        || filename.contains('/')
        || filename.contains('\\')
        || filename.contains("..")
        || filename.starts_with('.')
    {
        return Err(format!("Unsafe model filename rejected: '{filename}'"));
    }
    Ok(())
}

/// Enforces strict HTTPS-only download URLs with a host and no embedded credentials.
pub fn validate_https_url(url: &str) -> Result<(), String> {
    if url.len() > MAX_URL_LEN || url.chars().any(char::is_control) {
        return Err("Invalid download URL length or characters".to_string());
    }
    let parsed = Url::parse(url).map_err(|e| format!("Invalid download URL: {e}"))?;
    if parsed.scheme() != "https" {
        return Err(format!("Insecure non-HTTPS URL rejected: '{url}'"));
    }
    if parsed.host_str().is_none() || !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Download URL must have a host and no credentials".to_string());
    }
    Ok(())
}

/// Validates an optional SHA-256 hex digest (exactly 64 hex characters).
pub fn validate_sha256(sha256: Option<&str>) -> Result<(), String> {
    if let Some(value) = sha256 {
        if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("SHA-256 must be 64 hexadecimal characters".to_string());
        }
    }
    Ok(())
}

fn validate_size(size_bytes: u64) -> Result<(), String> {
    if size_bytes > MAX_COMPRESSED_BYTES {
        return Err(format!(
            "Model pack exceeds maximum size ceiling ({} bytes > {} bytes)",
            size_bytes, MAX_COMPRESSED_BYTES
        ));
    }
    Ok(())
}

/// Resolves a redirect `Location` against the current URL and requires HTTPS.
fn resolve_https_redirect(current: &str, location: &str) -> Result<String, String> {
    let base = Url::parse(current).map_err(|e| format!("Invalid current URL: {e}"))?;
    let next = base
        .join(location)
        .map_err(|e| format!("Invalid redirect location: {e}"))?;
    let next_str = next.to_string();
    validate_https_url(&next_str)?;
    Ok(next_str)
}

/// Returns the uncompressed target filename (strips trailing `.gz` if present).
pub fn uncompressed_filename(gz_filename: &str) -> Result<String, String> {
    validate_filename(gz_filename)?;
    let out = gz_filename
        .strip_suffix(".gz")
        .unwrap_or(gz_filename)
        .to_string();
    validate_filename(&out)?;
    Ok(out)
}

/// Returns the models directory inside `data_dir`, creating it if necessary.
pub fn models_dir(data_dir: &Path) -> Result<PathBuf, String> {
    let dir = data_dir.join("models");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create models dir: {e}"))?;
    Ok(dir)
}

/// Returns the final installed path for a catalog entry's uncompressed `.tzf` file.
pub fn installed_model_path(data_dir: &Path, entry: &CatalogEntry) -> Result<PathBuf, String> {
    let name = uncompressed_filename(&entry.filename)?;
    Ok(data_dir.join("models").join(name))
}

/// Returns the final installed path for the Silero VAD ONNX file.
pub fn installed_vad_path(data_dir: &Path, vad: &CatalogAsset) -> Result<PathBuf, String> {
    let name = uncompressed_filename(&vad.filename)?;
    Ok(data_dir.join("models").join(name))
}

/// Returns the final installed path for the tinylid language-detection model.
pub fn installed_lid_path(data_dir: &Path, lid: &CatalogAsset) -> Result<PathBuf, String> {
    let name = uncompressed_filename(&lid.filename)?;
    Ok(data_dir.join("models").join(name))
}

/// Downloads a `.gz` asset over HTTPS, verifies SHA-256 if present, decompresses safely,
/// and atomically installs it into `final_path`.
pub fn download_and_install(
    data_dir: &Path,
    url: &str,
    gz_filename: &str,
    expected_sha256: Option<&str>,
    expected_size: u64,
    mut on_progress: impl FnMut(u8),
) -> Result<PathBuf, String> {
    validate_https_url(url)?;
    validate_filename(gz_filename)?;
    validate_sha256(expected_sha256)?;
    validate_size(expected_size)?;

    let dir = models_dir(data_dir)?;
    let out_name = uncompressed_filename(gz_filename)?;
    let final_path = dir.join(&out_name);
    if final_path.exists() {
        on_progress(100);
        return Ok(final_path);
    }

    let serial = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_gz = dir.join(format!(".{out_name}.{}.{serial}.gz.part", std::process::id()));
    let tmp_out = dir.join(format!(".{out_name}.{}.{serial}.part", std::process::id()));

    let result = (|| -> Result<PathBuf, String> {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(60))
            .redirects(0)
            .build();
        let mut current_url = url.to_string();
        let mut hops = 0usize;
        let resp = loop {
            let response = agent
                .get(&current_url)
                .set("User-Agent", "KotoVox/0.1")
                .call()
                .map_err(|e| format!("Download failed: {e}"))?;
            let status = response.status();
            if !(300..400).contains(&status) {
                break response;
            }
            if hops >= MAX_REDIRECTS {
                return Err(format!("Too many redirects (max {MAX_REDIRECTS})"));
            }
            let location = response
                .header("Location")
                .map(str::to_owned)
                .ok_or_else(|| format!("Redirect response {status} without Location"))?;
            current_url = resolve_https_redirect(&current_url, &location)?;
            hops += 1;
        };

        let content_length = resp
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(expected_size);
        if content_length > MAX_COMPRESSED_BYTES {
            return Err(format!(
                "Remote content exceeds {} byte ceiling",
                MAX_COMPRESSED_BYTES
            ));
        }

        let mut reader = resp.into_reader();
        let mut gz_file =
            File::create(&tmp_gz).map_err(|e| format!("Failed to create temp file: {e}"))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; 64 * 1024];
        let mut received: u64 = 0;
        let mut last_pct: u8 = 0;

        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("Network read error: {e}"))?;
            if n == 0 {
                break;
            }
            received = received.saturating_add(n as u64);
            if received > MAX_COMPRESSED_BYTES {
                return Err(format!(
                    "Download exceeded maximum size ceiling ({} bytes)",
                    MAX_COMPRESSED_BYTES
                ));
            }
            hasher.update(&buf[..n]);
            gz_file
                .write_all(&buf[..n])
                .map_err(|e| format!("Disk write error: {e}"))?;
            if content_length > 0 {
                let pct = ((received as f64 / content_length as f64) * 90.0)
                    .round()
                    .clamp(0.0, 90.0) as u8;
                if pct != last_pct {
                    last_pct = pct;
                    on_progress(pct);
                }
            }
        }
        gz_file
            .flush()
            .map_err(|e| format!("Disk flush error: {e}"))?;
        drop(gz_file);

        let actual_hex = hex::encode(hasher.finalize());
        if let Some(expected) = expected_sha256 {
            let exp_norm = expected.trim().to_ascii_lowercase();
            if actual_hex != exp_norm {
                return Err(format!(
                    "SHA-256 mismatch: expected {exp_norm}, got {actual_hex}"
                ));
            }
        } else {
            log::warn!(
                "Model pack '{}' has no pinned SHA-256 in models.json (downloaded digest: {})",
                gz_filename,
                actual_hex
            );
        }

        on_progress(92);

        // Stream-decompress with hard ceiling to block zip bombs.
        if gz_filename.ends_with(".gz") {
            let in_file =
                File::open(&tmp_gz).map_err(|e| format!("Failed to reopen temp gz: {e}"))?;
            let mut decoder = GzDecoder::new(in_file).take(MAX_DECOMPRESSED_BYTES + 1);
            let mut out_file =
                File::create(&tmp_out).map_err(|e| format!("Failed to create temp output: {e}"))?;
            let copied = std::io::copy(&mut decoder, &mut out_file)
                .map_err(|e| format!("Decompression failed: {e}"))?;
            if copied > MAX_DECOMPRESSED_BYTES {
                return Err("Decompressed model exceeded safety ceiling".to_string());
            }
            out_file
                .sync_all()
                .map_err(|e| format!("Disk sync failed: {e}"))?;
            drop(out_file);
            fs::rename(&tmp_out, &final_path)
                .map_err(|e| format!("Atomic install rename failed: {e}"))?;
            let _ = fs::remove_file(&tmp_gz);
        } else {
            fs::rename(&tmp_gz, &final_path)
                .map_err(|e| format!("Atomic install rename failed: {e}"))?;
        }

        on_progress(100);
        Ok(final_path)
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp_gz);
        let _ = fs::remove_file(&tmp_out);
    }
    result
}

/// Deletes an installed model file if no other catalog entry shares the same `.tzf` pack.
pub fn delete_model_if_unshared(
    data_dir: &Path,
    catalog: &ModelCatalog,
    id: &str,
) -> Result<(), String> {
    let entry = catalog
        .find(id)
        .ok_or_else(|| format!("Unknown model id '{id}'"))?;
    if catalog
        .models
        .iter()
        .any(|other| other.id != entry.id && other.filename == entry.filename)
    {
        return Err(format!(
            "Model pack '{}' is shared by other languages and cannot be deleted alone",
            entry.name
        ));
    }
    let path = installed_model_path(data_dir, entry)?;
    if path.exists() {
        fs::remove_file(&path).map_err(|e| format!("Failed to delete model file: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids_and_paths() {
        assert!(validate_id("en").is_ok());
        assert!(validate_id("zh_cn").is_ok());
        assert!(validate_id("a").is_err());
        assert!(validate_id("../en").is_err());
        assert!(validate_id("EN").is_err());

        assert!(validate_filename("en-es-it-pt.tzf.gz").is_ok());
        assert!(validate_filename("../evil.tzf.gz").is_err());
        assert!(validate_filename("dir/file.tzf.gz").is_err());
        assert!(validate_filename(".hidden").is_err());

        assert!(validate_https_url("https://huggingface.co/file").is_ok());
        assert!(validate_https_url("http://huggingface.co/file").is_err());
        assert!(validate_https_url("https://user:pass@huggingface.co/file").is_err());
        assert!(validate_https_url("https://").is_err());
        assert!(validate_https_url("https://?query").is_err());
        assert!(validate_sha256(Some(&"a".repeat(64))).is_ok());
        assert!(validate_sha256(Some("abc")).is_err());
        assert!(validate_sha256(Some(&"g".repeat(64))).is_err());
        assert!(resolve_https_redirect("https://huggingface.co/a/b", "/c/d")
            .unwrap()
            .starts_with("https://huggingface.co/c/d"));
        assert!(resolve_https_redirect("https://huggingface.co/a", "http://evil.test/x").is_err());
    }

    #[test]
    fn bundled_catalog_parses_and_validates() {
        let cat = ModelCatalog::load().expect("catalog must parse cleanly");
        assert!(!cat.models.is_empty());
        assert!(cat.find("en").is_some());
        assert!(cat.lid.is_some());
    }

    #[test]
    fn refuses_deleting_shared_pack_but_deletes_unique_pack() {
        let cat = ModelCatalog::load().expect("catalog must parse cleanly");
        let dir = std::env::temp_dir().join(format!("kotovox-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        models_dir(&dir).unwrap();

        assert!(delete_model_if_unshared(&dir, &cat, "en").is_err());

        let unique = cat
            .models
            .iter()
            .find(|m| {
                cat.models
                    .iter()
                    .filter(|o| o.filename == m.filename)
                    .count()
                    == 1
            })
            .expect("catalog has at least one unshared pack");
        let path = installed_model_path(&dir, unique).unwrap();
        fs::write(&path, b"test").unwrap();
        delete_model_if_unshared(&dir, &cat, &unique.id).unwrap();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
