# Blockers and Unverified Items

This file records exact items that could not be compiled, signed, or runtime-verified on the build
host. None of these are claimed as working.

Premium gating now defaults to off: all languages are unlocked and the Upgrade tab is hidden by
 default. Set `KOTHON_PREMIUM_ENABLED=true` in `.env` (or the build environment) and rebuild the
Rust core to restore Pro gating.

## 1. Production keys, update host, and checkout URL are placeholders

- `nsh.json` `updater.publicKey` and `updater.packages.roots` hold local development public keys
  generated with `nsh keygen` (secret keys stay in ignored `keys/`); `updater.url` still points at
  `https://updates.example.com/kothon/latest.json`. These are not production release keys.
- `ext/voice-core/src/license.rs` `EMBEDDED_LICENSE_PUBKEY_HEX` is `REPLACE_WITH_PRODUCTION_KEY`.
- `src/config/app.ts` `CHECKOUT_URL` and `.env.example` use example domains.

Effect: license activation fails with an explicit "not configured" error, and OTA/full-app update
checks fail until configured with real keys and a real HTTPS host. `scripts/release-ota.sh` refuses
to run while updater keys remain placeholders.

Remediation: generate production keys with `nsh keygen`/`nsh certify`, embed the public keys, host
`latest.json` over HTTPS, set `KOTHON_LICENSE_PUBKEY_HEX` or replace the Rust constant, and complete
the replace checklist in `README.md`.

## 2. End-to-end macOS runtime dictation is not verified

- The Phase 1 gate (Rust workspace check/tests, NSH type check, NSH headless build/test) passes, but
  interactive macOS runtime behavior — microphone permission prompts, Accessibility permission,
  synthetic keyboard/Unicode injection, clipboard save/restore, and live CUDA/Metal/CPU TinyASR
  inference on a real model pack — was not exercised in this non-interactive build session.
- `src/data/models.json` was populated from the Hugging Face API with real sizes and SHA-256 hashes.
  Actual large model downloads, decompression, and inference were not run end-to-end.
- Reason: GUI permission dialogs require a signed app run by a logged-in user, and running the full
  catalog download/ASR pipeline was outside the automated check run.

Remediation: on a macOS test machine, run the app via `nsh run` (or a signed build), grant
Microphone + Accessibility, download one language pack in the Languages tab, and exercise dictation
and injection. Record results before release.

## 3. Windows code paths are not compiled or tested on this host

- Build host is macOS; `ext/voice-core/src/inject_win.rs` is behind `cfg(target_os = "windows")` and
  Windows-specific keyring/`windows-sys` dependencies were not compiled.
- Windows packaging (`nsh package --target windows`) and MSIX signing require a Windows host with the
  Rust MSVC toolchain and NSH; `scripts/build-desktop.sh windows` refuses to run on non-Windows hosts.

Remediation: run `cargo check --workspace` / `cargo test --workspace` on Windows, verify Unicode
injection and clipboard fallback, then build with `scripts/build-desktop.sh windows` (set
`WINDOWS_CERT_PATH` and `NSH_WINDOWS_CERT_PASSWORD` for a signed MSIX).

## 4. Desktop signing, notarization, and OTA release were not executed

- No Apple Developer ID identity, notarization profile, or Windows certificate was available.
- `scripts/build-desktop.sh` and `scripts/release-ota.sh` passed `bash -n` syntax checks only; no
  signed `.app`/`.nshpkg`/`latest.json` was produced.
- The current app embeds `voice-core` as a Rust nshm module, so a TSX-only OTA `.nshpkg` can update
  screens/services but native Rust changes still require a new full desktop app release.

Remediation: configure keys and certificates (see `README.md`), run the scripts on the respective
hosts, sign/notarize the macOS app, and verify an update from build N to N+1 including rollback.

## 5. Android IME scaffold is not compiled

- `mobile/android-ime/` contains a Kotlin `InputMethodService`, JNI bridge, and CMake/JNI shim over
  `voice_core.h`, but the host lacks Android Studio/SDK/NDK, Gradle, and Rust Android targets.
- Prebuilt `libvoice_core.a` files for `arm64-v8a`/`armeabi-v7a` are not present; they must be
  cross-compiled from `ext/voice-core` before Gradle can link them.
- On-device microphone permission, IME enablement, and `commitText` behavior were not tested.

Remediation: install Android SDK/NDK and Rust Android targets, cross-compile `libvoice_core.a` per
ABI, build the APK, and install/test on a physical device (including a model download before
airplane-mode dictation).

## 6. iOS keyboard scaffold is not compiled

- `mobile/ios-keyboard/` contains Swift `UIInputViewController` code, Info.plist, entitlements, and
  an optional XcodeGen spec referencing the `voice-core` C ABI, but the host lacks Xcode/iOS SDK and
  Rust iOS targets; no iOS static library or provisioning profile was available.
- App Group (`group.com.binarytech.kothon`) sharing, Keychain/App Group storage, and whether the
  keyboard extension receives microphone access on a physical device were not verified.
- The scaffold intentionally sets `RequestsOpenAccess=false`; the containing app must place models
  in the shared App Group container before offline keyboard dictation can work.

Remediation: create the containing app + keyboard extension in Xcode (or merge the XcodeGen output),
build `libvoice_core.a` for `aarch64-apple-ios`, configure matching App Groups/Keychain sharing, and
test on a physical device.

## 7. Repository has no git metadata

- The workspace is not currently a git repository, so `Cargo.lock`, `nsh.lock`, and the generated
  lockfile cannot be committed yet from this environment.

Remediation: initialize/attach the intended git repository and commit the lockfiles (never commit
`*.secret`, `.env`, or private keys).
