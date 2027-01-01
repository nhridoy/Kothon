# Kothon

Offline-first voice writing / dictation app built with **NSH** (native shell) and **TinyASR**
(quantized multilingual ASR). Audio stays in memory; transcribed text is never logged. Model packs
are verified by SHA-256 and stored locally; license tokens and OTA manifests use Ed25519.

> Placeholder identity (`Kothon`, `kothon`, `com.binarytech.kothon`) is intentionally used
> throughout. See [Rename checklist](#rename-checklist) before shipping.

## Repository layout

```
nsh.json                  NSH app config (id, capabilities, updater, theme)
package.json / nsh.lock   scripts + NSH lockfile
Cargo.toml / Cargo.lock   Rust workspace (ext/voice-core + third_party/tinyasr)
src/                      TSX app: screens, state, services, models.json
ext/voice-core/           Rust nshm module + C ABI (voice_core.h) + tests
third_party/tinyasr/      Pinned TinyASR source (Apache-2.0)
mobile/android-ime/       Kotlin InputMethodService + JNI scaffold
mobile/ios-keyboard/      Swift UIInputViewController scaffold
scripts/                  sync-models.mjs, build-desktop.sh, release-ota.sh
BLOCKERS.md               Unverified targets, keys, and host limits
THIRD_PARTY_NOTICES.md    Third-party licenses and attributions
```

## Requirements

- macOS or Linux/Windows host for development; `nsh` CLI **0.12.0** (https://nsh.dev)
- Rust toolchain (edition 2024; tested with rustc/cargo 1.101.0)
- Node.js (for `scripts/sync-models.mjs`, `scripts/release-ota.sh`) or Bun for lockfile/scripts
- For Phase 2 mobile builds: Android Studio/SDK/NDK + Rust Android targets; Xcode + Rust iOS targets

## Quick start (development)

```bash
nsh check          # Rust workspace check + TS type check
nsh build          # compile TSX to .nsh/out
nsh test           # headless NSH tests (Rust core + App.test.tsx)
nsh run            # run the desktop app
node scripts/sync-models.mjs   # refresh src/data/models.json from Hugging Face metadata
cargo check --workspace
cargo test --workspace
```

`src/data/models.json` is generated from real Hugging Face metadata (73 language entries, real byte
sizes and SHA-256 hashes, plus the Silero VAD asset). All languages are free (no Pro gating);
no model weights are bundled in the repo or app.

Speech accuracy comes from TinyASR; its authors report these word error rates on FLEURS and
Common Voice 17: English 7.8% / 13.5%, Bengali 14.4% / 9.9%. Expect more errors with noise.

## Local history and notes

Dictation history and saved notes stay on this computer only. The Rust `voice-core` store module
(`ext/voice-core/src/store.rs`) owns one file in the app data directory:

```
<app data dir>/words.json
```

- The file holds transcripts, notes, and learned/custom vocabulary pairs. It keeps up to **500
transcripts**, **500 notes**, and **200 vocabulary pairs**. Each text is trimmed and limited to
  **20,000 characters**. Local cleanup, vocabulary learning, and rewrites in `cleanup.rs` run in
  memory on this computer only.
- Writes go to `words.json.tmp` and then rename over `words.json`, so a crash does not leave a half
  written file.
- If the file is damaged, it is moved to `words.broken.json` and the store starts empty.
- The Home screen edits, deletes, and clears transcripts. The Saved tab adds, edits, and deletes
  notes. Both go through the `VoiceCore` module API.
- Live preview text, audio, and injected text never touch this file. The file is never uploaded or
  logged.
- The desktop app can store up to 10 minutes of audio per recording. Escape or **Cancel** discards
  the recording and zeroes the audio buffer.

## Rename checklist

Update these tokens consistently (use your product name/slug/ids; do not run a blind replace across
`third_party/`, `Cargo.lock`, or `.nsh/`):

| Placeholder | Meaning | Where |
| --- | --- | --- |
| `Kothon` | display/product name | `nsh.json` `name`, `src/config/app.ts` `APP_NAME`, `README.md`, UI copy grep, mobile labels/Info.plist, scripts/docs |
| `kothon` | URL slug / crate paths | `package.json` `name`, `src/config/app.ts` `APP_SLUG`, `scripts/release-ota.sh`, desktop paths, model storage docs |
| `com.binarytech.kothon` | bundle/app id | `nsh.json` `id`, `src/config/app.ts` `BUNDLE_ID`, `ext/voice-core/src/license.rs` `KEYRING_SERVICE`, `mobile/ios-keyboard/project.yml` bundle prefix, Android `applicationId` |
| `group.com.binarytech.kothon` | Apple App Group | `src/config/app.ts` `APP_GROUP`, `mobile/ios-keyboard/KothonKeyboard/Info.plist`, `KothonKeyboard.entitlements` |
| `com.binarytech.kothon.ime` | Android/JNI package | `src/config/app.ts` `JNI_PKG`, `mobile/android-ime/app/build.gradle.kts` namespace, Kotlin package dirs, `voice_core_jni.c` symbol names |
| `com.binarytech.kothon.keyboard` | iOS extension bundle id | `mobile/ios-keyboard/project.yml` (or Xcode target) |
| `https://updates.example.com/kothon` | updater base URL | `nsh.json` `updater.url`, `src/config/app.ts` `UPDATER_BASE_URL`, `nsh.json` `capabilities.network.hosts` (`updates.example.com`), `.env.example` |
| `https://example.com/kothon/upgrade` | checkout URL | `src/config/app.ts` `CHECKOUT_URL`, `src/services/billing.ts`, `.env.example` |

Linux keyring capability/features may also need review in `ext/voice-core/Cargo.toml`.

## License signing key

Offline license verification expects an Ed25519 public key:

1. Generate an Ed25519 keypair offline (keep the private key out of the repo/CI artifacts).
2. Put the 32-byte public key hex into `ext/voice-core/src/license.rs`
   (`EMBEDDED_LICENSE_PUBKEY_HEX`) before building, or set `KOTHON_LICENSE_PUBKEY_HEX` at runtime
   for development.
3. A token is `<base64url(canonical_payload_json)>.<base64url(ed25519_signature)>` where the signed
   payload bytes are canonical UTF-8 JSON with no whitespace, fields exactly:
   `license_id`, `tier` (`"pro"`), `issued_at` (ISO-8601), `expires_at` (ISO-8601 or `null`), `app`
   (`"kothon"`). The re-serialized payload must match the signed bytes byte-for-byte; unknown fields
   are rejected.
4. The active token is stored in OS secure storage (macOS Keychain / Windows Credential Manager /
   Secret Service), never in plaintext app data.

## OTA and update keys

Signed package/manifest keys are separate from the license key. Use the NSH two-level scheme
(https://nsh.dev/docs/ota-updates.md):

```bash
nsh keygen keys/root       # root key: keep keys/root.secret offline
nsh keygen keys/release    # release key: signs .nshpkg packages
nsh keygen keys/update     # manifest key: signs latest.json
nsh certify --root keys/root.secret --key keys/release.pub \
  --apps com.binarytech.kothon -o keys/release.cert
```

Then configure `nsh.json`:

- `updater.url`: HTTPS URL of `latest.json` (for example
  `https://updates.example.com/kothon/latest.json`)
- `updater.publicKey`: contents of `keys/update.pub` (not the path)
- `updater.packages.roots`: array containing the contents of `keys/root.pub`

Never commit `keys/*.secret` or `.env`; `.gitignore` excludes them.

### Premium feature toggle (`.env`)

Copy `.env.example` to `.env` and set the local flag. Real environment variables override `.env`.
The value is read when the Rust core is built, so rebuild after changing it.

```bash
KOTHON_PREMIUM_ENABLED=false   # turn off premium gating: all languages unlocked, Upgrade tab hidden (default)
KOTHON_PREMIUM_ENABLED=true    # keep Pro gating: one free language, Upgrade tab shown
```

### Build and publish an OTA package

```bash
# Release notes file (required by scripts/release-ota.sh)
printf 'What changed in this build.\n' > CHANGES.md

NSH_RELEASE_SECRET_KEY_PATH=keys/release.secret \
NSH_RELEASE_CERT_PATH=keys/release.cert \
NSH_UPDATE_SECRET_KEY_PATH=keys/update.secret \
OTA_BASE_URL=https://updates.example.com/kothon \
PREVIOUS_PACKAGES=dist/com.binarytech.kothon-1.nshpkg \
scripts/release-ota.sh
```

The script runs `nsh publish --key ... --cert ...` to produce a signed `.nshpkg`, then
`nsh update-manifest --package ... --key ... --base-url ... --previous-package ...` to write
`latest.json` and `latest.json.sig` (plus delta `.nshpatch` files when previous packages are given).
Upload packages/patches first, then the manifest, to the base URL. The script refuses to run until
real updater public keys are configured.

**Important:** `voice-core` is a Rust nshm module linked into the desktop app. A TSX-only OTA
package can update UI/services, but changes to Rust/native code require a new full app release.

## Desktop packaging and signing

```bash
scripts/build-desktop.sh host      # macos on macOS, windows on Windows
scripts/build-desktop.sh macos     # universal (or MACOS_ARCH=arm64|x86_64) signed app + archive
scripts/build-desktop.sh windows   # requires a Windows host; MSIX with WINDOWS_CERT_PATH

# Local test build without an Apple Developer ID (ad-hoc signed, this Mac only):
MACOS_SIGN_IDENTITY=- MACOS_ARCH=arm64 scripts/build-desktop.sh macos
```

- macOS: set `MACOS_SIGN_IDENTITY` to a `Developer ID Application: ...` identity. For distribution,
  notarize/staple the resulting `.app` with Apple's `notarytool`/`stapler` using your stored
  credentials, then create/upload the release archive and run `release-ota.sh` if using OTA. NSH
  packages macOS apps only when signed (`--sign -` ad-hoc is for local testing only).
- Windows: build on Windows with Rust MSVC + NSH; set `WINDOWS_CERT_PATH` (PFX) and
  `NSH_WINDOWS_CERT_PASSWORD` for a signed MSIX, or omit for an unsigned package. Test both x64 and
  arm64 runners as needed.
- Full binary update manifests (as opposed to `.nshpkg`) are produced with `nsh update-manifest`
  from the archives `nsh package` writes; configure hosting/release assets accordingly.

## Store and manual publishing

Store credentials are not bundled. Typical flow (consult current NSH docs for required flags):

- **Mac App Store**: `nsh package --target macos --format pkg --sign <identity> --profile
  <provisioning> --installer-sign <installer identity>` then `nsh publish macos ...`.
- **iOS**: build the containing app + keyboard extension with provisioning profiles
  (`--profile`, extension profiles in `nsh.json` `ios.extensions`) and upload with `nsh publish ios`.
- **Android**: build the IME APK/AAB with a release keystore (`--keystore`, `--key-alias`,
  `NSH_KEYSTORE_PASSWORD`) and upload with `nsh publish android`.
- **Windows**: `nsh package --target windows --format msix --sign cert.pfx`, then submit via
  Partner Center or `nsh publish windows` with configured credentials.
- **Direct download**: sign/notarize desktop builds, upload alongside `latest.json`, and point
  `updater.url` at it.

## Mobile scaffolds

- `mobile/android-ime/` — Kotlin `InputMethodService`, in-memory `AudioRecord` capture at 16 kHz,
  JNI shim over `voice_core.h`, `commitText` insertion. See its README for cross-compiling
  `libvoice_core.a` and Gradle steps.
- `mobile/ios-keyboard/` — Swift `UIInputViewController`, `AVAudioEngine` + `AVAudioConverter` to
  16 kHz mono float PCM, Swift wrapper over `voice_core.h`, App Group data directory,
  `textDocumentProxy.insertText`. See its README for Xcode/XcodeGen integration.

Both scaffolds are uncompiled/unverified on the current host; see `BLOCKERS.md`.

## Security and privacy checklist

- **Audio only in memory by default**: desktop capture buffer is zeroed on stop/cancel in
  `audio.rs`; mobile scaffolds keep PCM in memory only. A failed take is kept in zeroizing memory
  for the session so Retry can use it. If the user turns on **Save Failed Recordings** (default
  off), failed takes are also written as a local 16 kHz mono WAV (`recovery.wav`) in the app data
  directory and deleted on Retry or Discard. Audio is never logged, uploaded, or used for
  telemetry, and successful recordings are never written to disk.
- **No transcript logging**: Rust debug/info/warn/error paths never log transcribed text. History
  and notes are stored only on this computer in `<app data dir>/words.json` (atomic write, newest
  500 transcripts and 500 notes, 20,000 characters each, damaged file kept as `words.broken.json`).
- **Password fields**: on macOS, dictation refuses to start while Secure Event Input is on (for
  example, in a password field). The app shows the `PASSWORD_FIELD` error.
- **Recording limits**: desktop capture keeps at most 10 minutes of 16 kHz mono audio in memory;
  Cancel or Escape zeroes it without writing a transcript. Optional failed-take recovery stores at
  most one take locally as `recovery.wav`, only after a transcription error.
- **Diagnostics**: the last 10 attempts keep timing numbers only (audio length, transcription,
  cleanup, delivery, total) in memory. No audio or transcript text is stored there.
- **Download integrity**: HTTPS-only with strict TLS/redirect validation; size ceiling (100 MiB);
  temporary file in app data; SHA-256 verification when present; atomic rename; temp cleanup on
  error; ID/filename allowlist rejects traversal.
- **License storage**: OS-backed keyring; Ed25519 verification only; strict canonical JSON and
  ISO-8601 parsing; expires enforced.
- **Injection boundaries**: explicit macOS Microphone + Accessibility checks; Unicode chunks split
  safely; clipboard fallback restores clipboard only after paste when accessible, and leaves text
  copied for manual paste when Accessibility is missing.
- **OTA**: Ed25519 signatures only, HTTPS-only URLs, NSH monotonic build checks and boot rollback.
- **Secrets**: `.env`, `keys/*.secret`, and logs are git-ignored; `.env.example` has placeholders
  only. Lockfiles (`Cargo.lock`, `nsh.lock`, `package-lock.json`) are present and should be committed.

## Verification status

See `BLOCKERS.md` for what could not be verified. Before release, run on each target host:
`cargo check --workspace`, `cargo test --workspace`, `nsh check`, `nsh build`, `nsh test`, plus
platform signing/notarization and a physical-device dictation test (including airplane mode).
