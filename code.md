# End-to-End Build Spec: Multi-Platform Offline Voice Writing App (NSH + TinyASR)

You are an autonomous senior Rust + TypeScript systems engineer and product designer. Build a complete, secure, minimal-footprint, offline-first voice writing (dictation) application using **NSH (Native Shell)** and **TinyASR**.

## 0. Placeholder App Identity (Single Source of Truth)

The final product name is not yet decided. Use these placeholder tokens consistently everywhere so renaming later is a single search-and-replace:

- `APP_NAME`: `Kothon`
- `APP_SLUG`: `kothon`
- `BUNDLE_ID`: `com.binarytech.kothon`
- `APP_GROUP`: `group.com.binarytech.kothon`
- `JNI_PKG`: `com.binarytech.kothon.ime`
- `UPDATER_BASE_URL`: `https://updates.example.com/kothon`
- `MODEL_CDN_BASE_URL`: `https://huggingface.co/TelegramMessenger/TinyASR/resolve/main`

Define these constants in `nsh.json` and `src/config/app.ts`—never scatter hardcoded duplicates across screens or native code.

---

## 1. Non-Negotiable Agent Guardrails

1. **Docs first, zero guessing:** Before writing NSH or TinyASR code, inspect the installed CLI/crate versions and read the current docs from `https://nsh.dev/docs`, `https://github.com/longbridge/nsh`, `https://github.com/dkaraush/tinyasr`, and `https://huggingface.co/TelegramMessenger/TinyASR`. Match the exact installed APIs.
2. **No fake data or invented hashes:** Never fabricate SHA-256 hashes, file sizes, or download URLs. Fetch real metadata into `src/data/models.json` via `scripts/sync-models.mjs`. If network access is unavailable during the run, emit a valid schema with `"sha256": null` and log it in `BLOCKERS.md`.
3. **No hidden stubs in Phase 1 (Desktop):** Do not leave `todo!()`, `unimplemented!()`, or fake mock success responses in `ext/voice-core` desktop paths (`audio.rs`, `asr.rs`, `models.rs`, `inject_macos.rs`, `inject_win.rs`, `license.rs`, `lib.rs`).
4. **Honesty &amp;** `BLOCKERS.md` **rule:** Never pretend an unverified OS target, missing secret, or blocked API succeeded. If anything cannot be compiled, signed, or runtime-verified on the current host machine, write the exact reason and remediation steps into `BLOCKERS.md`.
5. **Hard stop-gates by phase:** Finish and verify **Phase 1 (Desktop)** completely green (`cargo check --workspace`, `tsc --noEmit`, and NSH host build/check) before scaffolding Phase 2 (Mobile extensions) and release scripts.
6. **Minimal RAM & footprint:** Do NOT use Electron or Chromium. Use **NSH** native backends (`nsh-platform-macos` / AppKit, `nsh-platform-windows` / Win32+Direct2D, UIKit on iOS, Android Views on Android).

---

## 2. Contract-First Schemas (Single Source of Truth)

Lock these exact interfaces across `src/`, `ext/voice-core/`, and `mobile/` before writing implementation code:

### A. `src/data/models.json` Schema

```
{
  "version": 1,
  "updated_at": "ISO-8601 string",
  "models": [
    {
      "id": "en",
      "name": "English",
      "native_name": "English",
      "filename": "tinyasr-en-int4.tzf.gz",
      "size_bytes": 0,
      "url": "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/tinyasr-en-int4.tzf.gz",
      "sha256": null
    }
  ]
}
```

*Strict rule:* `id` must match `/^[a-z0-9_-]{2,16}$/`. `filename` must contain no slashes or `..`.

### B. `ext/voice-core` Bridge API (`nshm` & `voice_core.h`)

All functions return structured `Result<T, VoiceCoreError>` (never panic across FFI boundaries):

- `getPermissions() -> { microphone: boolean, accessibility: boolean }`
- `requestPermissions() -> { microphone: boolean, accessibility: boolean }`
- `listModels() -> ModelStatus[]`
- `downloadModel(id: string) -> void` (emits progress events `0..100`)
- `deleteModel(id: string) -> void`
- `setActiveModel(id: string) -> void`
- `startDictation() -> void`
- `stopDictation(finalBeam = 2, smartCleanup = true, autoPunctuation = true, autoLanguage = true, conditionAudio = true, saveFailedAudio = false) -> { text: string, duration_ms: number, detected_language?: string | null, used_language?: string | null, transcribe_ms: number, cleanup_ms: number }` (beam width 1–8; default 2; runs on-device spoken-language detection and per-pause code-switching across installed languages; applies audio conditioning, local cleanup, and vocabulary; keeps failed takes for Retry; empty text with `detected_language` means the detected pack is not installed)
- `cancelDictation() -> void`
- `inputLevel() -> number` (current microphone RMS level in `0..=1` while listening)
- `listInputDevices() -> string[]` (available microphone names)
- `setInputDevice(name: string | null) -> void` (select an input device; `null` or empty uses the system default)
- `setQuietAudio(enabled: boolean) -> void` (macOS lowers and restores other output while recording)
- `getRecovery() -> { duration_ms: number, saved_to_disk: boolean } | null` (info about a kept failed take)
- `retryRecovery(finalBeam = 2, smartCleanup = true, autoPunctuation = true, autoLanguage = true) -> DictationResult` (transcribes the kept failed take; never injects; clears it on success)
- `discardRecovery() -> void` (deletes the kept failed take from memory and `recovery.wav`)
- `injectText(text: string, allowClipboardFallback?: boolean) -> { method: "unicode" | "clipboard" }`
- `premiumEnabled() -> bool` (build-time `KOTHON_PREMIUM_ENABLED` from `.env`; false turns off premium gating, unlocks all languages, and hides the Upgrade tab)
- `getEntitlement() -> { tier: "free" | "pro", free_model_id: string | null, expires_at: string | null }`
- `activateLicense(token: string) -> Entitlement`
- `previewDictation(windowSeconds = 8, beam = 1) -> string` (last chosen seconds of the active recording, in memory only)
- `startShortcutListener(shortcut: string) -> Promise<boolean>` (native global key-down/key-up detection)
- `stopShortcutListener() -> Promise<void>`
- `takeShortcutEvents() -> ShortcutEvent[]` (`{ pressed: boolean }`, in order)
- `listTranscripts() -> StoredTranscript[]` (newest first, from `words.json`)
- `saveTranscript(text: string, durationMs: number, method: string, timestamp: string) -> StoredTranscript`
- `updateTranscript(id: number, text: string) -> void`
- `deleteTranscript(id: number) -> void`
- `clearTranscripts() -> void`
- `listNotes() -> StoredNote[]` (newest first, from `words.json`)
- `saveNote(text: string, id: number | null) -> StoredNote` (create when `id` is `null`, else update)
- `deleteNote(id: number) -> void`
- `listVocabulary() -> StoredVocabEntry[]` (pairs from `words.json`)
- `addVocabulary(from: string, to: string, immediate = true) -> StoredVocabEntry[]` (applies on next dictation when `immediate`)
- `learnVocabulary(original: string, corrected: string) -> StoredVocabEntry[]` (one-word transcript edit learning; applies at 2 uses)
- `deleteVocabulary(from: string) -> StoredVocabEntry[]`
- `rewriteText(text: string, mode: "polish" | "prompt") -> string` (local cleanup or goal + requirements rewrite)

`StoredTranscript` is `{ id, text, duration_ms, method, timestamp }`, `StoredNote` is
`{ id, text, updated_at }`, and `StoredVocabEntry` is `{ from, to, uses }`. The `voice_core.h` C ABI keeps the synchronous functions above for
mobile scaffolds; the preview and store methods are nshm/TSX-only.

### C. Offline Ed25519 License Token Payload

Canonical UTF-8 JSON signed with Ed25519:

```
{
  "license_id": "string",
  "tier": "pro",
  "issued_at": "ISO-8601 string",
  "expires_at": "ISO-8601 string or null",
  "app": "kothon"
}
```

---

## 3. Security, Privacy & Supply-Chain Hardening (Mandatory)

1. **Offline-First Privacy Guarantee:**
   - Audio buffers live strictly in memory (zeroed on drop where feasible) and are **never** written to disk, logs, telemetry, or crash reports.
   - Transcribed text is **never** logged at `info`/`warn`/`error` level. Transcript history and saved notes live only on the local computer in `<app data dir>/words.json` (Rust `ext/voice-core/src/store.rs`): atomic write via `words.json.tmp`, newest first, at most 500 transcripts and 500 notes, each text 1–20,000 characters. A damaged file is renamed to `words.broken.json` and the store starts empty. The file is never synced, uploaded, or logged; live preview text stays in memory and never touches disk.
2. **Cryptography & OTA Update Integrity (**`nsh/updater`**):**
   - Use **Ed25519** signatures exclusively for `.nshpkg` OTA manifests and license tokens. Never use MD5, SHA-1, or custom HMAC schemes.
   - Enforce **HTTPS-only** (`https://`) with strict TLS certificate verification for all updater and model downloads.
   - Enforce **monotonic version checks** (anti-downgrade) and keep NSH's automatic rollback active if a new `.nshpkg` fails to boot cleanly.
3. **Model Pack Download Safety (**`models.rs`**):**
   - Stream `.tzf.gz` downloads to a temporary file inside the app data dir, enforce a **max file-size ceiling** (100 MiB per pack) to prevent disk exhaustion, verify **SHA-256** (when non-null in `models.json`), and only then perform an atomic rename into the final path.
   - Validate all filenames/IDs against a strict allowlist (`[a-z0-9_-]`) to prevent **path traversal** (`../` or zip/tar slip). Never unpack arbitrary paths.
   - On failure or cancellation, delete the temp file immediately.
4. **Licensing & Secret Storage (**`license.rs`**):**
   - Verify offline license tokens using an embedded **Ed25519 public key** against the canonical payload in Section 2C.
   - Store active license tokens and sensitive state in **OS-backed secure storage** (macOS Keychain, Windows Credential Manager, Android Keystore, iOS Keychain) — never plaintext JSON if sensitive.
   - **Never** commit private signing keys, API secrets, or real billing credentials to the repo. Provide `.env.example` and placeholder public keys clearly marked `REPLACE_WITH_PRODUCTION_KEY`.
5. **OS Permission & Text-Injection Boundaries:**
   - Check macOS Accessibility and Microphone permissions explicitly before recording/injecting; never bypass OS prompts.
   - On clipboard fallback (`Cmd+V` / `Ctrl+V`), save and restore the user's previous clipboard content after a short delay when possible.
   - On iOS, scope the shared `APP_GROUP` container strictly to downloaded model files and entitlement state with appropriate file protection.
6. **Supply-Chain Hygiene:**
   - Commit `Cargo.lock` and JS/TS lockfile (`bun.lock` or `package-lock.json`).
   - Do not use unverified `curl | sh` installers inside repo build scripts without documented verification.

---

## 4. UI / UX & Design System Instructions

Keep the UI **minimal, calm, native, and instant**—it should feel like a precision macOS/Windows utility, not a bloated web app.

1. **Visual Direction:**
   - **System-native theme:** Support **Light and Dark mode** automatically following OS appearance.
   - **Color tokens (Tailwind / theme constants):**
     - Surface: crisp neutral (`#FFFFFF` light / `#121214` dark), subtle card surface (`#F4F4F5` light / `#1C1C1F` dark), hairline border (`#E4E4E7` light / `#27272A` dark).
     - Accent: clean electric indigo/blue (`#2563EB` light / `#3B82F6` dark) for active dictation, primary buttons, and download progress.
     - Status colors: Ready/Success (`#16A34A`), Recording/Active (`#EF4444` subtle pulse), Locked/Warning (`#D97706`).
   - **Typography:** System UI font (`SF Pro` on macOS, `Segoe UI` on Windows, `Roboto` on Android) with tabular numerals (`tabular-nums`) for file sizes, download progress, and timestamps.
   - **Layout & Window Sizing:**
     - Desktop window: compact, crisp default size (`460 x 600` logical px, resizable), generous whitespace (`p-5`, `gap-4`), `rounded-xl` cards, zero clutter.
     - Top segmented tab bar (5 compact tabs): **Home**, **Languages**, **Saved**, **Upgrade**, **Settings**.
2. **Screen-by-Screen UX:**
   - `HomeScreen`**:** Hero `StatusPill` (`Idle`, `Listening…`, `Transcribing…`, `Permission Needed`), active language & hotkey badges, tactile **Test Mic / Start Dictation** button (or **Hold to Talk** when the setting is on), inline amber permission banner if missing, live preview card and **Cancel** button while listening (Escape also cancels), and **Transcript History** loaded from `words.json` with **Copy** / **Clear**, inline Edit, and per-row Delete.
   - `SavedScreen`**:** New-note input with **Add** button and a list of saved notes loaded from `words.json`, with inline Edit and per-row Delete and a remaining-count label. Everything stays on this computer.
   - `LanguagesScreen`**:** Search/filter input, vertical list of `LanguageRow` items (name + native name, size, status badge, progress bar, contextual action: `Download`, `Use`, `Unlock`, or `Delete`).
   - `UpgradeScreen`**:** Clear value framing (*"1 language is free forever. Unlock all offline languages once."*), simple pricing card + **Enter License Key** input (Desktop) or **Restore Purchases** / store button (Mobile). Zero dark patterns.
   - `SettingsScreen`**:** Grouped rows for **Dictation** (`<ShortcutInput>`, hold to talk, launch at startup, punctuation/capitalization, clipboard fallback), **Updates** (current app + `.nshpkg` version, **Check for Updates**), and **Privacy** (*"100% offline. Audio never leaves your device."* + `THIRD_PARTY_NOTICES`).
3. **Accessibility & Responsiveness:**
   - Every icon-only button has an accessible label/tooltip.
   - Visible focus rings for keyboard navigation.
   - Zero UI thread blocking—show immediate optimistic spinner/progress feedback for downloads and dictation.

---

## 5. Repository Layout

```
kothon/
├── nsh.json                    # NSH config (APP_NAME, BUNDLE_ID, updater URL, signing pubkey)
├── package.json
├── tsconfig.json
├── Cargo.toml                  # Workspace including ext/voice-core
├── .env.example                # Placeholder env vars (never real secrets)
├── src/
│   ├── config/
│   │   └── app.ts              # Placeholder identity constants
│   ├── app.tsx                 # Root router, theme & lifecycle
│   ├── state/
│   │   └── store.ts            # Reactive state (active lang, hotkey, license, updater)
│   ├── screens/
│   │   ├── HomeScreen.tsx
│   │   ├── LanguagesScreen.tsx
│   │   ├── SavedScreen.tsx
│   │   ├── UpgradeScreen.tsx
│   │   └── SettingsScreen.tsx
│   ├── components/
│   │   ├── LanguageRow.tsx
│   │   └── StatusPill.tsx
│   ├── services/
│   │   ├── bridge.ts           # Typed wrapper around ext/voice-core nshm API
│   │   ├── desktop.ts          # Tray, global shortcut, startup (nsh/desktop)
│   │   ├── updater.ts          # nsh/updater OTA + full binary update checks
│   │   └── billing.ts          # Entitlement + payment provider interface
│   └── data/
│       └── models.json         # TinyASR pack catalog (generated by scripts/sync-models.mjs)
├── ext/
│   └── voice-core/             # nshm Rust crate + C FFI
│       ├── Cargo.toml
│       ├── voice_core.h
│       └── src/
│           ├── lib.rs
│           ├── audio.rs
│           ├── vad.rs
│           ├── asr.rs
│           ├── models.rs
│           ├── store.rs          # local words.json history and notes
│           ├── inject_macos.rs
│           ├── inject_win.rs
│           └── license.rs
├── mobile/
│   ├── android-ime/            # Kotlin InputMethodService calling voice_core C API via JNI
│   └── ios-keyboard/           # Swift UIInputViewController + APP_GROUP sharing models
├── scripts/
│   ├── sync-models.mjs         # Fetches real TinyASR pack metadata into src/data/models.json
│   ├── release-ota.sh          # Builds signed .nshpkg + delta patch + manifest
│   └── build-desktop.sh        # Builds macOS (arm64/x86_64) and Windows (x64/arm64)
├── BLOCKERS.md                 # Any unverified API, missing secret, or host build limit
├── LICENSE
├── THIRD_PARTY_NOTICES.md
└── README.md                   # Rename guide, keygen, security checklist & store steps
```

---

## 6. Step-by-Step Execution Plan

### Phase 1: Tooling, Core & Desktop App (Must Be Green Before Phase 2)

1. Check `rustc`, `cargo`, `bun`/`node`, and `nsh` CLI. Install `nsh` if missing using the official method from `nsh.dev`.
2. Read the current `nsh` docs for `nsh.json`, `nsh/base`, `nsh/desktop` (`Tray`, global shortcuts, `<ShortcutInput>`), `nsh/updater`, and `nshm` Rust extensions.
3. Run `scripts/sync-models.mjs` to populate `src/data/models.json` from `TelegramMessenger/TinyASR` (include English, Bengali, Spanish, French, German, Arabic, Hindi, Urdu, Chinese, Japanese, Korean at minimum, or the full list).
4. Scaffold the NSH project, `src/config/app.ts`, `.env.example`, and Cargo workspace with `ext/voice-core`.
5. Implement `ext/voice-core` matching Section 2B/2C and all Section 3 security hardening rules.
6. Implement `src/services/desktop.ts`:
   - Set tray / menu bar icon with menu: `Start/Stop Dictation`, `Open Settings`, `Check for Updates`, `Quit`.
   - Do not call `Tray.set(...)` repeatedly while the menu is open (known Windows quirk).
   - Register the configurable global shortcut and keep running in the background when the window closes.
7. Implement `src/services/updater.ts` (`nsh/updater`), `src/services/billing.ts`, and all 4 TSX screens following Section 4 (UI/UX Design System).
8. **Verification Gate 1:** Run `cargo check --workspace`, `tsc --noEmit`, and the NSH build/check for the current host OS. Fix every error until green before continuing.

### Phase 2: Mobile Scaffolds, Release Scripts & Docs

9. Scaffold `mobile/android-ime` (Kotlin `InputMethodService` committing text via `currentInputConnection.commitText`) and `mobile/ios-keyboard` (Swift `UIInputViewController` using `APP_GROUP` model storage and `textDocumentProxy.insertText`).
10. Add `scripts/release-ota.sh`, `scripts/build-desktop.sh`, `LICENSE`, `THIRD_PARTY_NOTICES.md`, and `BLOCKERS.md`.
11. Write a crisp `README.md` with the exact find-and-replace checklist to rename `Kothon` / `kothon` / `com.binarytech.kothon`, required secrets/accounts, and exact build/test/OTA release commands.
12. **Final Summary:** Report exactly what compiled and passed on this machine, what is listed in `BLOCKERS.md`, and what requires manual signing/accounts.