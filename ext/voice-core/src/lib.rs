//! `voice-core` nshm native module + C FFI library for Kothon.
//!
//! Exports the `VoiceCore` module to TSX (imported from `"voice-core"`) and C ABI symbols
//! declared in `voice_core.h` for Android JNI and iOS Keyboard Extensions.

mod asr;
mod audio;
mod cleanup;
mod inject_macos;
mod inject_win;
mod license;
mod models;
mod quiet_audio;
mod recovery;
mod shortcut;
mod store;
mod vad;

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use nsh_core::prelude::*;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::asr::AsrEngine;
use crate::audio::Recorder;
use crate::license::{EntitlementState, activate_license as do_activate, current_entitlement};
use crate::models::{
    ModelCatalog, delete_model_if_unshared, download_and_install, installed_lid_path,
    installed_model_path, installed_vad_path, validate_id,
};
use crate::shortcut::ShortcutEvent;
use crate::store::{StoredNote, StoredTranscript, StoredVocabEntry};

/// Default free-tier language id matching `src/config/app.ts`.
const DEFAULT_FREE_MODEL_ID: &str = "en";

/// Whether premium gating is on. `KOTHON_PREMIUM_ENABLED=false` in `.env`
/// (or the build environment) turns off premium gating and unlocks all languages.
fn premium_features_enabled() -> bool {
    matches!(option_env!("KOTHON_PREMIUM_ENABLED"), Some("true"))
}

/// What the `voice-core` nshm exports to TSX.
#[native_module("voice-core")]
fn native(registry: &mut Registry) {
    registry.module::<VoiceCore>();
}

/// Structured error returned by all `voice-core` operations.
#[derive(Debug, Clone, Serialize)]
pub struct CoreError {
    pub code: &'static str,
    pub message: String,
}

impl CoreError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for CoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// OS permission status for microphone recording and text injection.
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct Permissions {
    /// Whether microphone recording permission is granted.
    pub microphone: bool,
    /// Whether accessibility / text-injection permission is granted.
    pub accessibility: bool,
}

/// Status of a language model pack in the catalog.
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct ModelStatus {
    /// Language id (e.g. `"en"`, `"bn"`).
    pub id: String,
    /// English display name.
    pub name: String,
    /// Native script display name.
    pub native_name: String,
    /// Upstream pack filename (no slashes).
    pub filename: String,
    /// Compressed pack size in bytes.
    pub size_bytes: u64,
    /// Verified HTTPS download URL.
    pub url: String,
    /// Verified SHA-256 hex digest, or `null` if unavailable.
    pub sha256: Option<String>,
    /// Whether the uncompressed pack is installed locally.
    pub downloaded: bool,
    /// Whether this language is currently active for dictation.
    pub active: bool,
    /// Whether this language is locked behind Pro entitlement.
    pub locked: bool,
}

/// Dictation transcription output returned by `stopDictation`.
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct DictationResult {
    /// Transcribed text (never logged).
    pub text: String,
    /// Recording duration in milliseconds.
    pub duration_ms: u64,
    /// Spoken language detected by tinylid, when confident enough.
    pub detected_language: Option<String>,
    /// Language id used for this transcription; `None` when the detected pack is missing.
    pub used_language: Option<String>,
    /// Time spent in language detection and transcription, in milliseconds.
    pub transcribe_ms: u64,
    /// Time spent in local cleanup and vocabulary substitution, in milliseconds.
    pub cleanup_ms: u64,
}

/// Summary of a kept failed recording, without any audio or text.
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct RecoveryInfo {
    /// Recording length in milliseconds.
    pub duration_ms: u64,
    /// Whether the failed take is also stored on this computer for restart recovery.
    pub saved_to_disk: bool,
}

/// Result of injecting text into the active app.
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct InjectResult {
    /// Delivery mechanism used: `"unicode"` or `"clipboard"`.
    pub method: String,
}

/// Active entitlement state.
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct Entitlement {
    /// Entitlement tier: `"free"` or `"pro"`.
    pub tier: String,
    /// The single language id unlocked on the free tier, if assigned.
    pub free_model_id: Option<String>,
    /// ISO-8601 expiration timestamp, or `null` for lifetime Pro / free tier.
    pub expires_at: Option<String>,
}

impl From<EntitlementState> for Entitlement {
    fn from(s: EntitlementState) -> Self {
        Self {
            tier: s.tier,
            free_model_id: s.free_model_id,
            expires_at: s.expires_at,
        }
    }
}

/// Download progress event payload (`0..100`).
#[derive(Debug, Clone, PartialEq, Serialize, JsObject)]
pub struct DownloadProgress {
    /// Catalog language id being downloaded.
    pub id: String,
    /// Progress percentage in `0..=100`.
    pub percent: u32,
}

thread_local! {
    static PROGRESS_LISTENERS: RefCell<Vec<Callback<DownloadProgress>>> = const { RefCell::new(Vec::new()) };
}

struct RuntimeState {
    data_dir: Option<PathBuf>,
    active_model_id: Option<String>,
    recorder: Option<Recorder>,
    pending_progress: Vec<DownloadProgress>,
    streamed_samples: usize,
    streamed_text: String,
}

impl RuntimeState {
    fn new() -> Self {
        Self {
            data_dir: None,
            active_model_id: None,
            recorder: None,
            pending_progress: Vec::new(),
            streamed_samples: 0,
            streamed_text: String::new(),
        }
    }
}

/// Kept separate from `RuntimeState` so ASR loading/inference never blocks the
/// recorder, live preview snapshots, or the voice indicator level meter.
struct EngineState {
    engine: Option<AsrEngine>,
    last_used: Option<std::time::Instant>,
}

impl EngineState {
    fn new() -> Self {
        Self {
            engine: None,
            last_used: None,
        }
    }
}

/// Kept separate from the recognizer so language detection never waits for ASR.
struct LidState {
    model: Option<tinyasr::lid::Model>,
}

impl LidState {
    fn new() -> Self {
        Self { model: None }
    }
}

fn state() -> &'static Arc<Mutex<RuntimeState>> {
    static STATE: OnceLock<Arc<Mutex<RuntimeState>>> = OnceLock::new();
    STATE.get_or_init(|| Arc::new(Mutex::new(RuntimeState::new())))
}

fn engine_state() -> &'static Arc<Mutex<EngineState>> {
    static ENGINE: OnceLock<Arc<Mutex<EngineState>>> = OnceLock::new();
    ENGINE.get_or_init(|| Arc::new(Mutex::new(EngineState::new())))
}

fn lid_state() -> &'static Arc<Mutex<LidState>> {
    static LID: OnceLock<Arc<Mutex<LidState>>> = OnceLock::new();
    LID.get_or_init(|| Arc::new(Mutex::new(LidState::new())))
}

/// One failed recording kept for Retry. Lives in zeroizing memory for this session.
struct RecoveryTake {
    pcm: Zeroizing<Vec<f32>>,
    duration_ms: u64,
    saved_to_disk: bool,
}

fn recovery_slot() -> &'static Arc<Mutex<Option<RecoveryTake>>> {
    static RECOVERY: OnceLock<Arc<Mutex<Option<RecoveryTake>>>> = OnceLock::new();
    RECOVERY.get_or_init(|| Arc::new(Mutex::new(None)))
}

fn selected_microphone() -> &'static Mutex<Option<String>> {
    static MIC: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    MIC.get_or_init(|| Mutex::new(None))
}

fn resolve_data_dir() -> Result<PathBuf, CoreError> {
    if let Ok(guard) = state().lock() {
        if let Some(dir) = &guard.data_dir {
            return Ok(dir.clone());
        }
    }
    let dir = match nsh_core::data_dir() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => std::env::temp_dir().join("kothon"),
    };
    std::fs::create_dir_all(&dir)
        .map_err(|e| CoreError::new("IO_ERROR", format!("Cannot create data dir: {e}")))?;
    if let Ok(mut guard) = state().lock() {
        guard.data_dir = Some(dir.clone());
    }
    Ok(dir)
}

fn load_catalog() -> Result<ModelCatalog, CoreError> {
    ModelCatalog::load().map_err(|e| CoreError::new("CATALOG_ERROR", e))
}

fn active_entitlement_state() -> EntitlementState {
    if !premium_features_enabled() {
        return EntitlementState {
            tier: "pro".to_string(),
            free_model_id: None,
            expires_at: None,
        };
    }
    current_entitlement(Some(DEFAULT_FREE_MODEL_ID.to_string()))
}

fn is_model_locked(ent: &EntitlementState, model_id: &str) -> bool {
    if ent.tier == "pro" {
        return false;
    }
    match &ent.free_model_id {
        Some(free_id) => free_id != model_id,
        None => model_id != DEFAULT_FREE_MODEL_ID,
    }
}

fn permissions_impl() -> Permissions {
    #[cfg(target_os = "macos")]
    {
        Permissions {
            microphone: inject_macos::microphone_authorized(),
            accessibility: inject_macos::accessibility_authorized(),
        }
    }
    #[cfg(target_os = "windows")]
    {
        Permissions {
            microphone: inject_win::microphone_authorized(),
            accessibility: inject_win::accessibility_authorized(),
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        Permissions {
            microphone: true,
            accessibility: false,
        }
    }
}

fn request_permissions_impl() -> Permissions {
    #[cfg(target_os = "macos")]
    {
        let mic = inject_macos::request_microphone_permission();
        let ax = inject_macos::request_accessibility_permission();
        Permissions {
            microphone: mic,
            accessibility: ax,
        }
    }
    #[cfg(target_os = "windows")]
    {
        Permissions {
            microphone: inject_win::request_microphone_permission(),
            accessibility: inject_win::request_accessibility_permission(),
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        permissions_impl()
    }
}

fn request_microphone_permission_impl() -> Permissions {
    #[cfg(target_os = "macos")]
    {
        Permissions {
            microphone: inject_macos::request_microphone_permission(),
            accessibility: inject_macos::accessibility_authorized(),
        }
    }
    #[cfg(target_os = "windows")]
    {
        Permissions {
            microphone: inject_win::request_microphone_permission(),
            accessibility: inject_win::accessibility_authorized(),
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        permissions_impl()
    }
}

fn request_accessibility_permission_impl() -> Permissions {
    #[cfg(target_os = "macos")]
    {
        Permissions {
            microphone: inject_macos::microphone_authorized(),
            accessibility: inject_macos::request_accessibility_permission(),
        }
    }
    #[cfg(target_os = "windows")]
    {
        Permissions {
            microphone: inject_win::microphone_authorized(),
            accessibility: inject_win::request_accessibility_permission(),
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        permissions_impl()
    }
}

fn list_models_impl() -> Result<Vec<ModelStatus>, CoreError> {
    let data_dir = resolve_data_dir()?;
    let catalog = load_catalog()?;
    let ent = active_entitlement_state();
    let active_id = state()
        .lock()
        .ok()
        .and_then(|g| g.active_model_id.clone())
        .or_else(|| ent.free_model_id.clone())
        .unwrap_or_else(|| DEFAULT_FREE_MODEL_ID.to_string());

    let mut out = Vec::with_capacity(catalog.models.len());
    for m in &catalog.models {
        let path = installed_model_path(&data_dir, m)
            .map_err(|e| CoreError::new("PATH_ERROR", e))?;
        let downloaded = path.exists();
        out.push(ModelStatus {
            id: m.id.clone(),
            name: m.name.clone(),
            native_name: m.native_name.clone(),
            filename: m.filename.clone(),
            size_bytes: m.size_bytes,
            url: m.url.clone(),
            sha256: m.sha256.clone(),
            downloaded,
            active: downloaded && m.id == active_id,
            locked: is_model_locked(&ent, &m.id),
        });
    }
    Ok(out)
}

fn emit_progress(id: &str, percent: u8) {
    if let Ok(mut guard) = state().lock() {
        guard.pending_progress.push(DownloadProgress {
            id: id.to_string(),
            percent: percent as u32,
        });
    }
}

fn flush_progress_to_js() {
    let batch = state()
        .lock()
        .ok()
        .map(|mut g| std::mem::take(&mut g.pending_progress))
        .unwrap_or_default();
    if batch.is_empty() {
        return;
    }
    PROGRESS_LISTENERS.with(|cell| {
        let listeners = cell.borrow().clone();
        for item in batch {
            for cb in &listeners {
                cb.post(item.clone());
            }
        }
    });
}

fn download_model_sync(id: &str, data_dir: &PathBuf) -> Result<(), CoreError> {
    validate_id(id).map_err(|e| CoreError::new("INVALID_ID", e))?;
    let catalog = load_catalog()?;
    let entry = catalog
        .find(id)
        .ok_or_else(|| CoreError::new("NOT_FOUND", format!("Unknown model id '{id}'")))?;

    let ent = active_entitlement_state();
    if is_model_locked(&ent, id) {
        return Err(CoreError::new(
            "LICENSE_REQUIRED",
            format!("Upgrade to Pro to download '{}'", entry.name),
        ));
    }

    // Ensure Silero VAD and the tiny language detector are installed before finishing.
    if let Some(vad) = &catalog.vad {
        let vad_path =
            installed_vad_path(data_dir, vad).map_err(|e| CoreError::new("PATH_ERROR", e))?;
        if !vad_path.exists() {
            download_and_install(
                data_dir,
                &vad.url,
                &vad.filename,
                vad.sha256.as_deref(),
                vad.size_bytes,
                |_| {},
            )
            .map_err(|e| CoreError::new("DOWNLOAD_FAILED", format!("VAD download failed: {e}")))?;
        }
    }
    if let Some(lid) = &catalog.lid {
        let lid_path =
            installed_lid_path(data_dir, lid).map_err(|e| CoreError::new("PATH_ERROR", e))?;
        if !lid_path.exists() {
            download_and_install(
                data_dir,
                &lid.url,
                &lid.filename,
                lid.sha256.as_deref(),
                lid.size_bytes,
                |_| {},
            )
            .map_err(|e| {
                CoreError::new("DOWNLOAD_FAILED", format!("Language detector download failed: {e}"))
            })?;
        }
    }

    let id_owned = id.to_string();
    download_and_install(
        data_dir,
        &entry.url,
        &entry.filename,
        entry.sha256.as_deref(),
        entry.size_bytes,
        |pct| emit_progress(&id_owned, pct),
    )
    .map_err(|e| CoreError::new("DOWNLOAD_FAILED", e))?;

    // Persist first claimed free-tier language and auto-select if none active.
    if ent.tier != "pro" && license::load_free_model_id().is_none() {
        let _ = license::store_free_model_id(id);
    }
    if let Ok(mut guard) = state().lock() {
        if guard.active_model_id.is_none() {
            guard.active_model_id = Some(id.to_string());
        }
    }
    Ok(())
}

fn delete_model_impl(id: &str) -> Result<(), CoreError> {
    validate_id(id).map_err(|e| CoreError::new("INVALID_ID", e))?;
    let data_dir = resolve_data_dir()?;
    let catalog = load_catalog()?;
    delete_model_if_unshared(&data_dir, &catalog, id)
        .map_err(|e| CoreError::new("DELETE_FAILED", e))?;
    if let Ok(mut guard) = state().lock() {
        if guard.active_model_id.as_deref() == Some(id) {
            guard.active_model_id = None;
        }
    }
    if let Ok(mut guard) = engine_state().lock() {
        if guard.engine.as_ref().is_some_and(|e| e.model_id() == id) {
            guard.engine = None;
        }
    }
    Ok(())
}

fn set_active_model_impl(id: &str) -> Result<(), CoreError> {
    validate_id(id).map_err(|e| CoreError::new("INVALID_ID", e))?;
    let data_dir = resolve_data_dir()?;
    let catalog = load_catalog()?;
    let entry = catalog
        .find(id)
        .ok_or_else(|| CoreError::new("NOT_FOUND", format!("Unknown model id '{id}'")))?;
    let ent = active_entitlement_state();
    if is_model_locked(&ent, id) {
        return Err(CoreError::new(
            "LICENSE_REQUIRED",
            format!("Upgrade to Pro to activate '{}'", entry.name),
        ));
    }
    let path = installed_model_path(&data_dir, entry)
        .map_err(|e| CoreError::new("PATH_ERROR", e))?;
    if !path.exists() {
        return Err(CoreError::new(
            "NOT_DOWNLOADED",
            format!("Model '{}' is not downloaded yet", entry.name),
        ));
    }
    if let Ok(mut guard) = state().lock() {
        guard.active_model_id = Some(id.to_string());
    }
    if let Ok(mut guard) = engine_state().lock() {
        guard.engine = None;
    }
    Ok(())
}

/// Whether a password field currently has the keyboard. Kothon stays silent then.
fn password_field_active() -> bool {
    #[cfg(target_os = "macos")]
    {
        inject_macos::secure_input_enabled()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

fn start_dictation_impl() -> Result<(), CoreError> {
    let perms = permissions_impl();
    if !perms.microphone {
        return Err(CoreError::new(
            "PERMISSION_DENIED",
            "Microphone permission is required before starting dictation",
        ));
    }
    if password_field_active() {
        return Err(CoreError::new(
            "PASSWORD_FIELD",
            "A password field has focus. Kothon does not listen while you type a password.",
        ));
    }

    let mut guard = state()
        .lock()
        .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
    if guard.recorder.is_some() {
        return Ok(());
    }
    let mic = selected_microphone().lock().ok().and_then(|g| g.clone());
    let recorder = Recorder::start_with_device(mic.as_deref())
        .map_err(|e| CoreError::new("AUDIO_ERROR", e))?;
    guard.recorder = Some(recorder);
    guard.streamed_samples = 0;
    guard.streamed_text.clear();
    drop(guard);
    quiet_audio::duck();
    Ok(())
}

/// Downloads the tiny language detector on demand if an older install has none.
fn ensure_lid_file(data_dir: &PathBuf, catalog: &ModelCatalog) -> Option<PathBuf> {
    let lid = catalog.lid.as_ref()?;
    let path = installed_lid_path(data_dir, lid).ok()?;
    if !path.exists() {
        download_and_install(
            data_dir,
            &lid.url,
            &lid.filename,
            lid.sha256.as_deref(),
            lid.size_bytes,
            |_| {},
        )
        .ok()?;
    }
    Some(path)
}

/// Returns `(language id, probability)` for the spoken audio, or `None` when
/// the detector is unavailable or heard no usable speech.
fn detect_spoken_language(
    data_dir: &PathBuf,
    catalog: &ModelCatalog,
    pcm_16k: &[f32],
) -> Option<(String, f32)> {
    let lid_path = ensure_lid_file(data_dir, catalog)?;
    let mut guard = lid_state().lock().ok()?;
    if guard.model.is_none() {
        let bytes = std::fs::read(&lid_path).ok()?;
        let mut model = tinyasr::lid::Model::from_bytes(&bytes).ok()?;
        if let Some(vad) = catalog.vad.as_ref().and_then(|v| installed_vad_path(data_dir, v).ok()) {
            if let Ok(vad_bytes) = std::fs::read(vad) {
                let _ = model.set_vad(&vad_bytes);
            }
        }
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 8))
            .unwrap_or(2);
        model.set_threads(threads);
        guard.model = Some(model);
    }
    let candidates: Vec<&str> = catalog.models.iter().map(|m| m.id.as_str()).collect();
    guard.model.as_ref()?.detect(pcm_16k, &candidates)
}

fn model_is_installed(data_dir: &PathBuf, entry: &crate::models::CatalogEntry) -> bool {
    installed_model_path(data_dir, entry)
        .map(|p| p.exists())
        .unwrap_or(false)
}

fn stop_dictation_impl(
    beam: usize,
    smart_cleanup: bool,
    auto_punctuation: bool,
    auto_language: bool,
    condition_audio: bool,
    save_failed_audio: bool,
) -> Result<DictationResult, CoreError> {
    let data_dir = resolve_data_dir()?;
    let (recorder, active_id) = {
        let mut guard = state()
            .lock()
            .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
        let rec = guard
            .recorder
            .take()
            .ok_or_else(|| CoreError::new("NOT_RECORDING", "No active dictation session"))?;
        let id = guard
            .active_model_id
            .clone()
            .or_else(license::load_free_model_id)
            .unwrap_or_else(|| DEFAULT_FREE_MODEL_ID.to_string());
        (rec, id)
    };

    quiet_audio::restore();
    let (mut pcm, duration_ms) = recorder
        .stop()
        .map_err(|e| CoreError::new("AUDIO_ERROR", e))?;
    if condition_audio {
        audio::condition_pcm(&mut pcm);
    }

    let transcribe_started = std::time::Instant::now();
    let attempt = (|| -> Result<DictationResult, CoreError> {
    let catalog = load_catalog()?;
    let vocab = store::list_vocabulary(&data_dir);
    let phrases: Vec<String> = vocab.iter().map(|v| v.to.clone()).collect();
    let mut detected_language: Option<String> = None;
    let mut used_language: Option<String> = Some(active_id.clone());
    let mut raw_text: Option<String> = None;

    // Only detect on clips long enough to judge; short clips skip the extra step.
    if auto_language && pcm.len() >= 24_000 {
        let segments = vad::split_speech_segments(&pcm);
        if segments.len() >= 2 {
            let mut seg_langs: Vec<(usize, usize, Option<String>)> = Vec::with_capacity(segments.len());
            let mut any_detected = false;
            for (s, e) in &segments {
                let slice = &pcm[*s..*e];
                let detected = if slice.len() >= 16_000 {
                    detect_spoken_language(&data_dir, &catalog, slice)
                        .filter(|(lang, p)| {
                            *p >= 0.62 && *lang != active_id && catalog.find(lang).is_some()
                        })
                        .map(|(lang, _)| lang)
                } else {
                    None
                };
                if detected.is_some() {
                    any_detected = true;
                }
                seg_langs.push((*s, *e, detected));
            }

            if any_detected {
                // If any spoken chunk needs a missing pack, suggest it and insert nothing.
                let missing = seg_langs.iter().find_map(|(_, _, lang)| {
                    let lang = lang.as_ref()?;
                    let entry = catalog.find(lang)?;
                    (!model_is_installed(&data_dir, entry)).then(|| lang.clone())
                });
                if let Some(lang) = missing {
                    return Ok(DictationResult {
                        text: String::new(),
                        duration_ms,
                        detected_language: Some(lang),
                        used_language: None,
                        transcribe_ms: transcribe_started.elapsed().as_millis() as u64,
                        cleanup_ms: 0,
                    });
                }

                let ent = active_entitlement_state();
                let resolved: Vec<(usize, usize, String)> = seg_langs
                    .iter()
                    .map(|(s, e, lang)| {
                        let usable = lang
                            .as_ref()
                            .filter(|id| {
                                catalog
                                    .find(id)
                                    .map(|en| model_is_installed(&data_dir, en))
                                    .unwrap_or(false)
                                    && !is_model_locked(&ent, id)
                            })
                            .cloned();
                        (*s, *e, usable.unwrap_or_else(|| active_id.clone()))
                    })
                    .collect();
                let mut unique: Vec<String> = Vec::new();
                for (_, _, lang) in &resolved {
                    if !unique.contains(lang) {
                        unique.push(lang.clone());
                    }
                }
                if unique.len() > 1 {
                    // Merge adjacent chunks with the same language, then transcribe each run.
                    let mut runs: Vec<(String, usize, usize)> = Vec::new();
                    for (s, e, lang) in resolved {
                        if let Some(last) = runs.last_mut() {
                            if last.0 == lang {
                                last.2 = e;
                                continue;
                            }
                        }
                        runs.push((lang, s, e));
                    }
                    let mut parts: Vec<String> = Vec::new();
                    let mut used: Vec<String> = Vec::new();
                    for (lang, s, e) in runs {
                        let t = transcribe_pcm_with_catalog(
                            &data_dir,
                            &catalog,
                            &lang,
                            &pcm[s..e],
                            beam,
                            &phrases,
                        )?;
                        let t = t.trim();
                        if !t.is_empty() {
                            parts.push(t.to_string());
                            if !used.contains(&lang) {
                                used.push(lang);
                            }
                        }
                    }
                    raw_text = Some(parts.join(" "));
                    used_language = Some(if used.len() > 1 {
                        used.join("+")
                    } else {
                        used.first().cloned().unwrap_or_else(|| active_id.clone())
                    });
                } else {
                    let lang = unique[0].clone();
                    used_language = Some(lang.clone());
                    if lang != active_id {
                        detected_language = Some(lang.clone());
                    }
                    raw_text = Some(transcribe_pcm_with_catalog(
                        &data_dir,
                        &catalog,
                        &lang,
                        &pcm,
                        beam,
                        &phrases,
                    )?);
                }
            }
        }
        if raw_text.is_none() {
            if let Some((lang, probability)) = detect_spoken_language(&data_dir, &catalog, &pcm) {
                if probability >= 0.55 && lang != active_id {
                    if let Some(entry) = catalog.find(&lang) {
                        detected_language = Some(lang.clone());
                        let installed = model_is_installed(&data_dir, entry);
                        let ent = active_entitlement_state();
                        let locked = is_model_locked(&ent, &lang);
                        if !installed {
                            // Do not insert words from the wrong language model.
                            return Ok(DictationResult {
                                text: String::new(),
                                duration_ms,
                                detected_language,
                                used_language: None,
                                transcribe_ms: transcribe_started.elapsed().as_millis() as u64,
                                cleanup_ms: 0,
                            });
                        }
                        if !locked {
                            used_language = Some(lang);
                        }
                    }
                }
            }
            let target_id = used_language
                .clone()
                .unwrap_or_else(|| active_id.clone());
            raw_text = Some(transcribe_pcm_with_catalog(
                &data_dir,
                &catalog,
                &target_id,
                &pcm,
                beam,
                &phrases,
            )?);
        }
    } else {
        raw_text = Some(transcribe_pcm_with_catalog(
            &data_dir,
            &catalog,
            &active_id,
            &pcm,
            beam,
            &phrases,
        )?);
        used_language = Some(active_id.clone());
    }

    let raw = raw_text.unwrap_or_default();
    let transcribe_ms = transcribe_started.elapsed().as_millis() as u64;
    let cleanup_started = std::time::Instant::now();
    let text = cleanup::clean_transcript(&raw, smart_cleanup, auto_punctuation, &vocab);
    let cleanup_ms = cleanup_started.elapsed().as_millis() as u64;
    Ok(DictationResult {
        text,
        duration_ms,
        detected_language,
        used_language,
        transcribe_ms,
        cleanup_ms,
    })
    })();

    match attempt {
        Ok(result) => {
            drop(pcm); // Zeroizing buffer wiped on drop.
            Ok(result)
        }
        Err(err) => {
            let has_speech = pcm.len() >= 16_000 && vad::rms_energy(&pcm) >= 0.0015;
            if has_speech {
                let saved = save_failed_audio
                    && recovery::save_wav(&recovery::recovery_path(&data_dir), &pcm).is_ok();
                if let Ok(mut slot) = recovery_slot().lock() {
                    *slot = Some(RecoveryTake {
                        pcm,
                        duration_ms,
                        saved_to_disk: saved,
                    });
                }
            } else {
                drop(pcm);
            }
            Err(err)
        }
    }
}

/// Default final beam width when the caller does not choose one.
const DEFAULT_FINAL_BEAM: usize = 2;

fn transcribe_pcm_with_active_model(
    data_dir: &PathBuf,
    model_id: &str,
    pcm_16k: &[f32],
    beam: usize,
) -> Result<String, CoreError> {
    let catalog = load_catalog()?;
    transcribe_pcm_with_catalog(data_dir, &catalog, model_id, pcm_16k, beam, &[])
}

fn transcribe_pcm_with_catalog(
    data_dir: &PathBuf,
    catalog: &ModelCatalog,
    model_id: &str,
    pcm_16k: &[f32],
    beam: usize,
    phrases: &[String],
) -> Result<String, CoreError> {
    let entry = catalog
        .find(model_id)
        .ok_or_else(|| CoreError::new("NOT_FOUND", format!("Unknown model id '{model_id}'")))?;
    let asr_path = installed_model_path(data_dir, entry)
        .map_err(|e| CoreError::new("PATH_ERROR", e))?;
    if !asr_path.exists() {
        return Err(CoreError::new(
            "NOT_DOWNLOADED",
            format!(
                "Language pack '{}' is not downloaded yet. Open Languages to download it.",
                entry.name
            ),
        ));
    }
    let vad = catalog
        .vad
        .as_ref()
        .ok_or_else(|| CoreError::new("CATALOG_ERROR", "VAD asset missing from catalog"))?;
    let vad_path = installed_vad_path(data_dir, vad)
        .map_err(|e| CoreError::new("PATH_ERROR", e))?;
    if !vad_path.exists() {
        return Err(CoreError::new(
            "NOT_DOWNLOADED",
            "Silero VAD file is missing. Re-download the language pack.",
        ));
    }

    let mut guard = engine_state()
        .lock()
        .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
    let needs_load = guard
        .engine
        .as_ref()
        .is_none_or(|e| e.model_id() != model_id);
    if needs_load {
        let engine = AsrEngine::load(model_id, &asr_path, &vad_path)
            .map_err(|e| CoreError::new("ASR_LOAD_ERROR", e))?;
        guard.engine = Some(engine);
    }
    let engine = guard
        .engine
        .as_ref()
        .ok_or_else(|| CoreError::new("ASR_LOAD_ERROR", "ASR engine unavailable"))?;
    let result = engine
        .transcribe(pcm_16k, beam, phrases)
        .map_err(|e| CoreError::new("ASR_ERROR", e))?;
    let last = std::time::Instant::now();
    guard.last_used = Some(last);
    drop(guard);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(300));
        if let Ok(mut guard) = engine_state().lock() {
            if guard.last_used.map(|t| t <= last).unwrap_or(true) {
                guard.engine = None;
                guard.last_used = None;
            }
        }
    });
    Ok(result)
}

/// Transcribes only the last few seconds of the active recording for a live preview.
///
/// Privacy: the snapshot stays in zeroizing memory and is never logged or saved.
fn preview_dictation_impl(window_seconds: usize, beam: usize) -> Result<String, CoreError> {
    let preview_window_samples = 16_000usize.saturating_mul(window_seconds.clamp(1, 30));
    let data_dir = resolve_data_dir()?;
    let (pcm, model_id) = {
        let guard = state()
            .lock()
            .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
        let Some(recorder) = guard.recorder.as_ref() else {
            return Ok(String::new());
        };
        let pcm = recorder
            .recent_snapshot(preview_window_samples)
            .map_err(|e| CoreError::new("AUDIO_ERROR", e))?;
        let id = guard
            .active_model_id
            .clone()
            .or_else(license::load_free_model_id)
            .unwrap_or_else(|| DEFAULT_FREE_MODEL_ID.to_string());
        (pcm, id)
    };
    if pcm.len() < 4800 {
        return Ok(String::new());
    }
    transcribe_pcm_with_active_model(&data_dir, &model_id, &pcm, beam)
}

/// Transcribes the entire active recording for streaming injection while dictating.
///
/// Privacy: the snapshot stays in zeroizing memory and is never logged or saved.
fn transcribe_current_dictation_impl(beam: usize) -> Result<String, CoreError> {
    let data_dir = resolve_data_dir()?;
    let (pcm, model_id, total) = {
        let guard = state()
            .lock()
            .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
        let Some(recorder) = guard.recorder.as_ref() else {
            return Ok(String::new());
        };
        let already = guard.streamed_samples;
        let (pcm, total) = recorder
            .streaming_snapshot(already)
            .map_err(|e| CoreError::new("AUDIO_ERROR", e))?;
        let id = guard
            .active_model_id
            .clone()
            .or_else(license::load_free_model_id)
            .unwrap_or_else(|| DEFAULT_FREE_MODEL_ID.to_string());
        (pcm, id, total)
    };
    // Keep the streamed sample cursor moving even for silence, so a long pause
    // does not make every later tick reprocess the same audio.
    let new_text = if pcm.len() >= 4800 {
        transcribe_pcm_with_active_model(&data_dir, &model_id, &pcm, beam)?
    } else {
        String::new()
    };
    let mut guard = state()
        .lock()
        .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
    guard.streamed_samples = total;
    if !new_text.trim().is_empty() {
        if guard.streamed_text.is_empty() {
            guard.streamed_text = new_text.trim().to_string();
        } else {
            guard.streamed_text.push(' ');
            guard.streamed_text.push_str(new_text.trim());
        }
    }
    Ok(guard.streamed_text.clone())
}

fn input_level_impl() -> Result<f64, CoreError> {
    let guard = state()
        .lock()
        .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
    let Some(recorder) = guard.recorder.as_ref() else {
        return Ok(0.0);
    };
    recorder
        .level()
        .map(|level| f64::from(level))
        .map_err(|e| CoreError::new("AUDIO_ERROR", e))
}

fn cancel_dictation_impl() -> Result<(), CoreError> {
    let rec = state()
        .lock()
        .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?
        .recorder
        .take();
    if let Some(recorder) = rec {
        recorder.cancel();
    }
    if let Ok(mut guard) = state().lock() {
        guard.streamed_samples = 0;
        guard.streamed_text.clear();
    }
    quiet_audio::restore();
    Ok(())
}

fn ensure_recovery_loaded(data_dir: &PathBuf) {
    if recovery_slot().lock().ok().is_some_and(|slot| slot.is_some()) {
        return;
    }
    let path = recovery::recovery_path(data_dir);
    if !path.exists() {
        return;
    }
    if let Ok(pcm) = recovery::load_wav(&path) {
        if !pcm.is_empty() {
            if let Ok(mut slot) = recovery_slot().lock() {
                *slot = Some(RecoveryTake {
                    duration_ms: recovery::duration_ms(pcm.len()),
                    pcm,
                    saved_to_disk: true,
                });
            }
        }
    }
}

fn get_recovery_impl() -> Result<Option<RecoveryInfo>, CoreError> {
    let data_dir = resolve_data_dir()?;
    ensure_recovery_loaded(&data_dir);
    let guard = recovery_slot()
        .lock()
        .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
    Ok(guard.as_ref().map(|r| RecoveryInfo {
        duration_ms: r.duration_ms,
        saved_to_disk: r.saved_to_disk,
    }))
}

fn discard_recovery_impl() -> Result<(), CoreError> {
    let data_dir = resolve_data_dir()?;
    if let Ok(mut slot) = recovery_slot().lock() {
        *slot = None;
    }
    let _ = recovery::delete(&recovery::recovery_path(&data_dir));
    Ok(())
}

fn retry_recovery_impl(
    beam: usize,
    smart_cleanup: bool,
    auto_punctuation: bool,
    auto_language: bool,
) -> Result<DictationResult, CoreError> {
    let data_dir = resolve_data_dir()?;
    ensure_recovery_loaded(&data_dir);
    let (pcm, duration_ms) = {
        let guard = recovery_slot()
            .lock()
            .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
        let Some(take) = guard.as_ref() else {
            return Err(CoreError::new("NOT_FOUND", "No failed recording to retry"));
        };
        (Zeroizing::new(take.pcm.to_vec()), take.duration_ms)
    };
    let active_id = state()
        .lock()
        .ok()
        .and_then(|g| g.active_model_id.clone())
        .or_else(license::load_free_model_id)
        .unwrap_or_else(|| DEFAULT_FREE_MODEL_ID.to_string());
    let catalog = load_catalog()?;
    let vocab = store::list_vocabulary(&data_dir);
    let phrases: Vec<String> = vocab.iter().map(|v| v.to.clone()).collect();
    let transcribe_started = std::time::Instant::now();
    let mut detected_language = None;
    let mut used_language = Some(active_id.clone());
    if auto_language && pcm.len() >= 24_000 {
        if let Some((lang, probability)) = detect_spoken_language(&data_dir, &catalog, &pcm) {
            if probability >= 0.55 && lang != active_id {
                if let Some(entry) = catalog.find(&lang) {
                    detected_language = Some(lang.clone());
                    if !model_is_installed(&data_dir, entry) {
                        return Ok(DictationResult {
                            text: String::new(),
                            duration_ms,
                            detected_language,
                            used_language: None,
                            transcribe_ms: transcribe_started.elapsed().as_millis() as u64,
                            cleanup_ms: 0,
                        });
                    }
                    if !is_model_locked(&active_entitlement_state(), &lang) {
                        used_language = Some(lang);
                    }
                }
            }
        }
    }
    let target = used_language.clone().unwrap_or_else(|| active_id.clone());
    let raw = transcribe_pcm_with_catalog(&data_dir, &catalog, &target, &pcm, beam, &phrases)?;
    let transcribe_ms = transcribe_started.elapsed().as_millis() as u64;
    let cleanup_started = std::time::Instant::now();
    let text = cleanup::clean_transcript(&raw, smart_cleanup, auto_punctuation, &vocab);
    let cleanup_ms = cleanup_started.elapsed().as_millis() as u64;
    drop(pcm);
    if let Ok(mut slot) = recovery_slot().lock() {
        *slot = None;
    }
    let _ = recovery::delete(&recovery::recovery_path(&data_dir));
    Ok(DictationResult {
        text,
        duration_ms,
        detected_language,
        used_language,
        transcribe_ms,
        cleanup_ms,
    })
}

fn set_input_device_impl(name: Option<String>) -> Result<(), CoreError> {
    let cleaned = name
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty());
    let mut guard = selected_microphone()
        .lock()
        .map_err(|_| CoreError::new("LOCK_ERROR", "State lock poisoned"))?;
    *guard = cleaned;
    Ok(())
}

#[cfg(target_os = "macos")]
fn set_tray_only_mode_impl(enabled: bool) -> Result<(), CoreError> {
    use cocoa::appkit::{NSApp, NSApplication, NSApplicationActivationPolicy};
    unsafe {
        let app = NSApp();
        if enabled {
            app.setActivationPolicy_(NSApplicationActivationPolicy::NSApplicationActivationPolicyAccessory);
        } else {
            app.setActivationPolicy_(NSApplicationActivationPolicy::NSApplicationActivationPolicyRegular);
        }
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn set_tray_only_mode_impl(_enabled: bool) -> Result<(), CoreError> {
    Ok(())
}

fn inject_text_impl(text: &str, allow_clipboard_fallback: bool) -> Result<InjectResult, CoreError> {
    #[cfg(target_os = "macos")]
    {
        let method = inject_macos::inject_text(text, allow_clipboard_fallback)
            .map_err(|e| CoreError::new("INJECT_ERROR", e))?;
        Ok(InjectResult {
            method: method.to_string(),
        })
    }
    #[cfg(target_os = "windows")]
    {
        let method = inject_win::inject_text(text, allow_clipboard_fallback)
            .map_err(|e| CoreError::new("INJECT_ERROR", e))?;
        Ok(InjectResult {
            method: method.to_string(),
        })
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if allow_clipboard_fallback {
            let mut cb = arboard::Clipboard::new()
                .map_err(|e| CoreError::new("INJECT_ERROR", format!("Clipboard unavailable: {e}")))?;
            cb.set_text(text.to_string())
                .map_err(|e| CoreError::new("INJECT_ERROR", format!("Clipboard write failed: {e}")))?;
            Ok(InjectResult {
                method: "clipboard".to_string(),
            })
        } else {
            Err(CoreError::new(
                "UNSUPPORTED_PLATFORM",
                "Direct keystroke injection is supported on macOS and Windows",
            ))
        }
    }
}

/// Offline speech recognition, model management, text injection, and licensing.
#[module]
pub struct VoiceCore;

#[module]
impl VoiceCore {
    /// Checks OS microphone and accessibility permissions.
    pub fn get_permissions() -> Result<Permissions, CoreError> {
        Ok(permissions_impl())
    }

    /// Requests OS microphone and accessibility permissions where supported.
    pub fn request_permissions() -> Result<Permissions, CoreError> {
        Ok(request_permissions_impl())
    }

    /// Requests only microphone permission where supported.
    pub fn request_microphone_permission() -> Result<Permissions, CoreError> {
        Ok(request_microphone_permission_impl())
    }

    /// Requests only accessibility permission where supported.
    pub fn request_accessibility_permission() -> Result<Permissions, CoreError> {
        Ok(request_accessibility_permission_impl())
    }

    /// Lists all TinyASR language packs with download, active, and lock status.
    pub fn list_models(_cx: &mut ModuleCx) -> Result<Vec<ModelStatus>, CoreError> {
        list_models_impl()
    }

    /// Subscribes to download progress events (`0..=100`). Returns a stop function.
    pub fn on_download_progress(
        #[args(progress)] listener: Callback<DownloadProgress>,
    ) -> Stop {
        PROGRESS_LISTENERS.with(|cell| {
            cell.borrow_mut().push(listener);
        });
        Stop::new(|| {
            PROGRESS_LISTENERS.with(|cell| {
                cell.borrow_mut().clear();
            });
        })
    }

    /// Downloads, verifies SHA-256, decompresses, and atomically installs a model pack.
    pub async fn download_model(id: String) -> Result<(), CoreError> {
        let data_dir = resolve_data_dir()?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let res = download_model_sync(&id, &data_dir);
            let _ = tx.send(res);
        });
        loop {
            flush_progress_to_js();
            match rx.try_recv() {
                Ok(res) => {
                    flush_progress_to_js();
                    return res;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    timer(std::time::Duration::from_millis(50)).await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err(CoreError::new("THREAD_ERROR", "Download worker exited"));
                }
            }
        }
    }

    /// Deletes a downloaded language pack from disk.
    pub fn delete_model(id: String, _cx: &mut ModuleCx) -> Result<(), CoreError> {
        delete_model_impl(&id)
    }

    /// Selects the active downloaded language pack for dictation.
    pub fn set_active_model(id: String, _cx: &mut ModuleCx) -> Result<(), CoreError> {
        set_active_model_impl(&id)
    }

    /// Begins in-memory 16 kHz mono microphone recording.
    pub fn start_dictation() -> Result<(), CoreError> {
        start_dictation_impl()
    }

    /// Stops recording, runs offline transcription with `final_beam` (1-8), applies local cleanup, and zeroes the audio buffer.
    pub async fn stop_dictation(
        final_beam: u32,
        smart_cleanup: Option<bool>,
        auto_punctuation: Option<bool>,
        auto_language: Option<bool>,
        condition_audio: Option<bool>,
        save_failed_audio: Option<bool>,
    ) -> Result<DictationResult, CoreError> {
        let beam = (final_beam as usize).clamp(1, 8);
        let smart_cleanup = smart_cleanup.unwrap_or(true);
        let auto_punctuation = auto_punctuation.unwrap_or(true);
        let auto_language = auto_language.unwrap_or(true);
        let condition_audio = condition_audio.unwrap_or(true);
        let save_failed_audio = save_failed_audio.unwrap_or(false);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(stop_dictation_impl(
                beam,
                smart_cleanup,
                auto_punctuation,
                auto_language,
                condition_audio,
                save_failed_audio,
            ));
        });
        loop {
            match rx.try_recv() {
                Ok(res) => return res,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    timer(std::time::Duration::from_millis(25)).await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err(CoreError::new("THREAD_ERROR", "Transcription worker exited"));
                }
            }
        }
    }

    /// Cancels an active dictation session and zeroes the audio buffer immediately.
    pub fn cancel_dictation() -> Result<(), CoreError> {
        cancel_dictation_impl()
    }

    /// Returns the current microphone input level in `0..=1` while listening (0 when idle).
    pub fn input_level() -> Result<f64, CoreError> {
        input_level_impl()
    }

    /// Lists available microphone input device names.
    pub fn list_input_devices() -> Result<Vec<String>, CoreError> {
        Ok(audio::list_input_devices())
    }

    /// Selects a microphone by name; `None` or empty uses the system default.
    pub fn set_input_device(name: Option<String>) -> Result<(), CoreError> {
        set_input_device_impl(name)
    }

    /// Enables or disables Quiet Audio for future recordings (macOS).
    pub fn set_quiet_audio(enabled: bool) -> Result<(), CoreError> {
        quiet_audio::set_enabled(enabled);
        Ok(())
    }

    /// Switches the macOS activation policy so a tray-only app has no Dock icon.
    pub fn set_tray_only_mode(enabled: bool) -> Result<(), CoreError> {
        set_tray_only_mode_impl(enabled)
    }

    /// Returns info about a kept failed recording, loading it from disk if allowed.
    pub fn get_recovery() -> Result<Option<RecoveryInfo>, CoreError> {
        get_recovery_impl()
    }

    /// Retries a kept failed recording without injecting text; clears the kept take on success.
    pub async fn retry_recovery(
        final_beam: u32,
        smart_cleanup: Option<bool>,
        auto_punctuation: Option<bool>,
        auto_language: Option<bool>,
    ) -> Result<DictationResult, CoreError> {
        let beam = (final_beam as usize).clamp(1, 8);
        let smart_cleanup = smart_cleanup.unwrap_or(true);
        let auto_punctuation = auto_punctuation.unwrap_or(true);
        let auto_language = auto_language.unwrap_or(true);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(retry_recovery_impl(
                beam,
                smart_cleanup,
                auto_punctuation,
                auto_language,
            ));
        });
        loop {
            match rx.try_recv() {
                Ok(res) => return res,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    timer(std::time::Duration::from_millis(25)).await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err(CoreError::new("THREAD_ERROR", "Recovery worker exited"));
                }
            }
        }
    }

    /// Deletes a kept failed recording from memory and disk.
    pub fn discard_recovery() -> Result<(), CoreError> {
        discard_recovery_impl()
    }

    /// Starts native global key-down/key-up detection for `shortcut`.
    ///
    /// Returns `false` when the OS refused the shortcut or the platform is unsupported.
    pub async fn start_shortcut_listener(shortcut: String) -> Result<bool, CoreError> {
        #[cfg(target_os = "macos")]
        {
            // Carbon hot keys are installed and removed on the UI main thread.
            match run_on_main_thread(move || shortcut::start(&shortcut)).await {
                Ok(result) => result,
                Err(e) => Err(CoreError::new("MAIN_THREAD_ERROR", e.to_string())),
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            shortcut::start(&shortcut)
        }
    }

    /// Stops native global shortcut detection.
    pub async fn stop_shortcut_listener() {
        #[cfg(target_os = "macos")]
        {
            let _ = run_on_main_thread(shortcut::stop).await;
        }
        #[cfg(not(target_os = "macos"))]
        {
            shortcut::stop();
        }
    }

    /// Drains the global shortcut press/release events since the last call, in order.
    pub fn take_shortcut_events() -> Vec<ShortcutEvent> {
        shortcut::take_events()
    }

    /// Transcribes the last `window_seconds` of the active recording with `beam` for a live preview.
    pub async fn preview_dictation(
        window_seconds: u32,
        beam: u32,
    ) -> Result<String, CoreError> {
        let window = (window_seconds as usize).clamp(1, 30);
        let beam = (beam as usize).clamp(1, 8);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(preview_dictation_impl(window, beam));
        });
        loop {
            match rx.try_recv() {
                Ok(res) => return res,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    timer(std::time::Duration::from_millis(25)).await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err(CoreError::new("THREAD_ERROR", "Preview worker exited"));
                }
            }
        }
    }

    /// Transcribes the whole active recording with `beam` for streaming injection while dictating.
    pub async fn transcribe_current_dictation(
        beam: u32,
    ) -> Result<String, CoreError> {
        let beam = (beam as usize).clamp(1, 8);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(transcribe_current_dictation_impl(beam));
        });
        loop {
            match rx.try_recv() {
                Ok(res) => return res,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    timer(std::time::Duration::from_millis(25)).await;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    return Err(CoreError::new("THREAD_ERROR", "Streaming worker exited"));
                }
            }
        }
    }

    /// Lists saved transcripts, newest first (stored on this computer only).
    pub fn list_transcripts(_cx: &mut ModuleCx) -> Result<Vec<StoredTranscript>, CoreError> {
        let data_dir = resolve_data_dir()?;
        Ok(store::list_transcripts(&data_dir))
    }

    /// Saves one transcript to the local history file.
    pub fn save_transcript(
        text: String,
        duration_ms: u64,
        method: String,
        timestamp: String,
        _cx: &mut ModuleCx,
    ) -> Result<StoredTranscript, CoreError> {
        let data_dir = resolve_data_dir()?;
        store::save_transcript(&data_dir, &text, duration_ms, &method, &timestamp)
    }

    /// Replaces the text of a saved transcript.
    pub fn update_transcript(id: u64, text: String, _cx: &mut ModuleCx) -> Result<(), CoreError> {
        let data_dir = resolve_data_dir()?;
        store::update_transcript(&data_dir, id, &text)
    }

    /// Deletes one saved transcript.
    pub fn delete_transcript(id: u64, _cx: &mut ModuleCx) -> Result<(), CoreError> {
        let data_dir = resolve_data_dir()?;
        store::delete_transcript(&data_dir, id)
    }

    /// Deletes every saved transcript.
    pub fn clear_transcripts(_cx: &mut ModuleCx) -> Result<(), CoreError> {
        let data_dir = resolve_data_dir()?;
        store::clear_transcripts(&data_dir)
    }

    /// Lists saved notes, newest first (stored on this computer only).
    pub fn list_notes(_cx: &mut ModuleCx) -> Result<Vec<StoredNote>, CoreError> {
        let data_dir = resolve_data_dir()?;
        Ok(store::list_notes(&data_dir))
    }

    /// Creates a note, or replaces the text of an existing note when `id` is given.
    pub fn save_note(
        text: String,
        id: Option<u64>,
        _cx: &mut ModuleCx,
    ) -> Result<StoredNote, CoreError> {
        let data_dir = resolve_data_dir()?;
        store::save_note(&data_dir, &text, id)
    }

    /// Deletes one saved note.
    pub fn delete_note(id: u64, _cx: &mut ModuleCx) -> Result<(), CoreError> {
        let data_dir = resolve_data_dir()?;
        store::delete_note(&data_dir, id)
    }

    /// Lists learned and custom vocabulary pairs.
    pub fn list_vocabulary(_cx: &mut ModuleCx) -> Result<Vec<StoredVocabEntry>, CoreError> {
        let data_dir = resolve_data_dir()?;
        Ok(store::list_vocabulary(&data_dir))
    }

    /// Adds or updates a vocabulary pair. `immediate` makes it apply on the next dictation.
    pub fn add_vocabulary(
        from: String,
        to: String,
        immediate: Option<bool>,
        _cx: &mut ModuleCx,
    ) -> Result<Vec<StoredVocabEntry>, CoreError> {
        let data_dir = resolve_data_dir()?;
        store::add_vocabulary(&data_dir, &from, &to, immediate.unwrap_or(true))
    }

    /// Learns a one-word fix after the user edits a saved transcript.
    pub fn learn_vocabulary(
        original: String,
        corrected: String,
        _cx: &mut ModuleCx,
    ) -> Result<Vec<StoredVocabEntry>, CoreError> {
        let data_dir = resolve_data_dir()?;
        store::learn_correction(&data_dir, &original, &corrected)
    }

    /// Deletes one vocabulary pair by its heard phrase.
    pub fn delete_vocabulary(
        from: String,
        _cx: &mut ModuleCx,
    ) -> Result<Vec<StoredVocabEntry>, CoreError> {
        let data_dir = resolve_data_dir()?;
        store::delete_vocabulary(&data_dir, &from)
    }

    /// Rewrites text locally: `polish` cleans it, `prompt` builds a goal and requirements list.
    pub fn rewrite_text(text: String, mode: String) -> Result<String, CoreError> {
        let data_dir = resolve_data_dir()?;
        let vocab = store::list_vocabulary(&data_dir);
        Ok(cleanup::rewrite_text(&text, &mode, &vocab))
    }

    /// Injects text into the focused application using Unicode events or clipboard fallback.
    pub fn inject_text(
        text: String,
        allow_clipboard_fallback: Option<bool>,
    ) -> Result<InjectResult, CoreError> {
        inject_text_impl(&text, allow_clipboard_fallback.unwrap_or(true))
    }

    /// Whether premium gating is enabled (from `KOTHON_PREMIUM_ENABLED` in `.env`).
    pub fn premium_enabled() -> Result<bool, CoreError> {
        Ok(premium_features_enabled())
    }

    /// Returns the current entitlement tier and free-tier language id.
    pub fn get_entitlement() -> Result<Entitlement, CoreError> {
        Ok(active_entitlement_state().into())
    }

    /// Verifies an offline Ed25519 license token and stores it in OS-backed secure storage.
    pub fn activate_license(token: String) -> Result<Entitlement, CoreError> {
        let ent = do_activate(&token, Some(DEFAULT_FREE_MODEL_ID.to_string()))
            .map_err(|e| CoreError::new("INVALID_LICENSE", e))?;
        Ok(ent.into())
    }
}

// ---------------------------------------------------------------------------
// C ABI (voice_core.h) — panic-free JSON envelopes for Android JNI & iOS
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct FfiOk<T: Serialize> {
    ok: bool,
    data: T,
}

#[derive(Serialize)]
struct FfiErr<'a> {
    ok: bool,
    error: &'a CoreError,
}

fn into_c_json<T: Serialize>(res: Result<T, CoreError>) -> *mut c_char {
    let json = match res {
        Ok(data) => serde_json::to_string(&FfiOk { ok: true, data })
            .unwrap_or_else(|_| "{\"ok\":false,\"error\":{\"code\":\"SERIALIZE\",\"message\":\"json error\"}}".to_string()),
        Err(ref error) => serde_json::to_string(&FfiErr { ok: false, error })
            .unwrap_or_else(|_| "{\"ok\":false,\"error\":{\"code\":\"SERIALIZE\",\"message\":\"json error\"}}".to_string()),
    };
    CString::new(json)
        .unwrap_or_else(|_| CString::new("{\"ok\":false,\"error\":{\"code\":\"NUL\",\"message\":\"nul byte\"}}").unwrap())
        .into_raw()
}

fn c_call<T: Serialize>(f: impl FnOnce() -> Result<T, CoreError> + std::panic::UnwindSafe) -> *mut c_char {
    match std::panic::catch_unwind(f) {
        Ok(res) => into_c_json(res),
        Err(_) => into_c_json::<()>(Err(CoreError::new("PANIC", "Unexpected internal panic"))),
    }
}

fn read_cstr(ptr: *const c_char) -> Result<String, CoreError> {
    if ptr.is_null() {
        return Err(CoreError::new("NULL_ARG", "Null string pointer"));
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(|s| s.to_string())
        .map_err(|e| CoreError::new("UTF8_ERROR", format!("Invalid UTF-8: {e}")))
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_set_data_dir(path_utf8: *const c_char) -> *mut c_char {
    c_call(|| {
        let p = PathBuf::from(read_cstr(path_utf8)?);
        std::fs::create_dir_all(&p)
            .map_err(|e| CoreError::new("IO_ERROR", format!("Failed to create data dir: {e}")))?;
        if let Ok(mut guard) = state().lock() {
            guard.data_dir = Some(p);
        }
        Ok(serde_json::json!({ "configured": true }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_get_permissions() -> *mut c_char {
    c_call(|| Ok(permissions_impl()))
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_request_permissions() -> *mut c_char {
    c_call(|| Ok(request_permissions_impl()))
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_list_models() -> *mut c_char {
    c_call(list_models_impl)
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_download_model(id_utf8: *const c_char) -> *mut c_char {
    c_call(|| {
        let id = read_cstr(id_utf8)?;
        let data_dir = resolve_data_dir()?;
        download_model_sync(&id, &data_dir)?;
        Ok(serde_json::json!({ "downloaded": true }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_delete_model(id_utf8: *const c_char) -> *mut c_char {
    c_call(|| {
        let id = read_cstr(id_utf8)?;
        delete_model_impl(&id)?;
        Ok(serde_json::json!({ "deleted": true }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_set_active_model(id_utf8: *const c_char) -> *mut c_char {
    c_call(|| {
        let id = read_cstr(id_utf8)?;
        set_active_model_impl(&id)?;
        Ok(serde_json::json!({ "active": id }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_start_dictation() -> *mut c_char {
    c_call(|| {
        start_dictation_impl()?;
        Ok(serde_json::json!({ "recording": true }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_stop_dictation() -> *mut c_char {
    c_call(|| stop_dictation_impl(DEFAULT_FINAL_BEAM, true, true, true, true, false))
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_cancel_dictation() -> *mut c_char {
    c_call(|| {
        cancel_dictation_impl()?;
        Ok(serde_json::json!({ "cancelled": true }))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_inject_text(
    text_utf8: *const c_char,
    allow_clipboard_fallback: c_int,
) -> *mut c_char {
    c_call(|| {
        let text = read_cstr(text_utf8)?;
        inject_text_impl(&text, allow_clipboard_fallback != 0)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_get_entitlement() -> *mut c_char {
    c_call(|| Ok(active_entitlement_state()))
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_activate_license(token_utf8: *const c_char) -> *mut c_char {
    c_call(|| {
        let token = read_cstr(token_utf8)?;
        do_activate(&token, Some(DEFAULT_FREE_MODEL_ID.to_string()))
            .map_err(|e| CoreError::new("INVALID_LICENSE", e))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn voice_core_transcribe_pcm(pcm: *const f32, len: usize) -> *mut c_char {
    c_call(|| {
        if pcm.is_null() && len > 0 {
            return Err(CoreError::new("NULL_ARG", "Null PCM pointer"));
        }
        let slice = if len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(pcm, len) }
        };
        let data_dir = resolve_data_dir()?;
        let model_id = state()
            .lock()
            .ok()
            .and_then(|g| g.active_model_id.clone())
            .or_else(license::load_free_model_id)
            .unwrap_or_else(|| DEFAULT_FREE_MODEL_ID.to_string());
        let raw = transcribe_pcm_with_active_model(&data_dir, &model_id, slice, DEFAULT_FINAL_BEAM)?;
        let vocab = store::list_vocabulary(&data_dir);
        let text = cleanup::clean_transcript(&raw, true, true, &vocab);
        let duration_ms = ((len as f64 / audio::TARGET_SAMPLE_RATE as f64) * 1000.0) as u64;
        Ok(DictationResult {
            text,
            duration_ms,
            detected_language: None,
            used_language: Some(model_id),
            transcribe_ms: 0,
            cleanup_ms: 0,
        })
    })
}
