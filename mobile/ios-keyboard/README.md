# KotoVox iOS keyboard scaffold

Swift `UIInputViewController` (`KeyboardViewController.swift`) that captures in-memory audio with
`AVAudioEngine`, downsamples to 16 kHz mono float PCM (`AVAudioConverter`), transcribes offline via the
`voice-core` C ABI (`voice_core_transcribe_pcm`), and inserts text with
`textDocumentProxy.insertText`.

## Contents

- `KotoVoxKeyboard/KeyboardViewController.swift` — keyboard UI and in-memory capture/transcription flow.
- `KotoVoxKeyboard/VoiceCore.swift` — Swift wrapper over `voice_core.h`, sets the App Group data dir.
- `KotoVoxKeyboard/BridgingHeader.h` — includes `ext/voice-core/voice_core.h`.
- `KotoVoxKeyboard/Info.plist` — keyboard extension declaration (`RequestsOpenAccess=false`), `KotoVoxAppGroup`.
- `KotoVoxKeyboard/KotoVoxKeyboard.entitlements` — App Group `group.com.example.kotovox`.
- `project.yml` — optional XcodeGen spec for the extension target.

## Integration steps

1. Add the keyboard extension target to the KotoVox iOS app in Xcode (or generate with
   `xcodegen generate` and merge into the app workspace).
2. Build `voice-core` as an iOS static library for `aarch64-apple-ios` (device) and
   `aarch64-apple-ios-sim` (simulator), and link `libvoice_core.a` plus `AVFoundation`, `Security`, and
   the system frameworks it needs.
3. Use the same App Group (`group.com.example.kotovox`) in both the app and extension entitlements. The
   extension calls `voice_core_set_data_dir` with `<container>/KotoVoxData`, so models and entitlement
   state stay inside the App Group.
4. Add `NSMicrophoneUsageDescription` to the **containing app's** Info.plist and enable the KotoVox
   keyboard in Settings → General → Keyboard → Keyboards → Extensions.
5. Models must be downloaded into the App Group container by the containing app (or a setup flow);
   the keyboard has `RequestsOpenAccess=false` and does not open network sockets.

## Verification status

This scaffold was not compiled in the macOS Phase 1 run: it requires Xcode, an iOS deployment target, and
Rust iOS targets/toolchains. Audio capture inside keyboard extensions also depends on iOS granting
microphone access to the extension, which must be validated on a physical device. See `BLOCKERS.md`.
