# KotoVox Android IME scaffold

Kotlin `InputMethodService` (`KotoVoxImeService.kt`) that captures 16 kHz mono PCM in memory with
`AudioRecord`, converts it to float samples, transcribes offline through the `voice-core` C ABI
(`voice_core_transcribe_pcm`), and commits the result with `currentInputConnection.commitText(text, 1)`.

## Layout

- `app/src/main/java/com/example/kotovox/ime/KotoVoxImeService.kt` — keyboard service + in-memory capture UI.
- `app/src/main/java/com/example/kotovox/ime/VoiceCoreBridge.kt` — JNI declarations.
- `app/src/main/cpp/voice_core_jni.c` — thin JNI shim over `ext/voice-core/voice_core.h`.
- `app/src/main/cpp/CMakeLists.txt` — links `prebuilt/<abi>/libvoice_core.a`.
- `app/src/main/AndroidManifest.xml` — IME service, `RECORD_AUDIO`, `INTERNET`, no backup.

## Build steps (requires Android NDK + Rust Android targets)

1. Install Rust targets: `rustup target add aarch64-linux-android armv7-linux-androideabi`.
2. Build `voice-core` as a static library for each ABI (use `cargo-ndk` or explicit linker config), then copy
   `libvoice_core.a` into `app/src/main/cpp/prebuilt/<abi>/` for `arm64-v8a` and `armeabi-v7a`.
3. Build the APK with Android Studio or `./gradlew assembleDebug` (Gradle wrapper is not committed; use an
   installed Gradle 8.9+).
4. Grant microphone access to KotoVox in Android settings, enable "KotoVox Voice Keyboard" in
   Settings → System → Languages & input → On-screen keyboard, and select it in a text field.

The keyboard calls `voice_core_set_data_dir(filesDir/kotovox)` so models live in app-private storage.
Models must be downloaded before dictation; `VoiceCoreBridge.downloadModel(id)` is exposed for a companion
screen or setup flow. Audio is never written to disk.

## Verification status

Not compiled in this repository's macOS Phase 1 run: the Android SDK/NDK/Gradle toolchain and Rust Android
targets were not installed on the build host. See `BLOCKERS.md` at the repository root.

Model downloads require the standard TinyASR license acceptance and network access; after install,
dictation runs fully offline.
