# KotoVox Design System

A minimal, calm, native offline voice-writing utility for macOS and Windows (Desktop primary, Mobile extensions planned in Phase 2).

## Targets

- **Desktop (primary, Phase 1):** macOS (AppKit) and Windows (Win32/Direct2D). Window defaults to `460 × 600` logical pt, resizable down to `380 × 500`. Compact pointer + keyboard controls (28–36 pt height), hover washes, visible focus rings, tabular numerals for sizes, progress, and timestamps.
- **Mobile (Phase 2):** iOS Keyboard Extension (`UIInputViewController`) and Android IME (`InputMethodService`), sharing the `voice-core` C ABI and downloaded models.

## Visual Language & Semantic Tokens

Defined in `nsh.json` under `"tailwind"` and exposed as semantic class sets in `src/ui/tokens.ts`. Presentation code never writes raw hex colors.

| Role | Light | Dark | Token |
| --- | --- | --- | --- |
| Surface | `#FFFFFF` | `#121214` | `surface-light` / `surface-dark` |
| Card | `#F4F4F5` | `#1C1C1F` | `card-light` / `card-dark` |
| Hairline Border | `#E4E4E7` | `#27272A` | `line-light` / `line-dark` |
| Primary Text | `#09090B` | `#FAFAFA` | `ink-light` / `ink-dark` |
| Muted Text | `#71717A` | `#A1A1AA` | `subtle-light` / `subtle-dark` |
| Accent | `#2563EB` | `#3B82F6` | `accent-light` / `accent-dark` |
| Ready / Success | `#16A34A` | `#16A34A` | `success` |
| Recording / Active | `#EF4444` | `#EF4444` | `recording` |
| Locked / Warning | `#D97706` | `#D97706` | `warning` |

- **Radii:** `rounded-card` (`12pt`) for cards/panels, `rounded-control` (`8pt`) for buttons/inputs, `rounded-full` for pills and status dots.
- **Spacing:** `p-5` outer screen padding, `gap-4` between sections, `p-4` inside cards.
- **Typography:** System UI font (`SF Pro` / `Segoe UI` / `Roboto`), `tabular-nums` on file sizes, download percentages, durations, and timestamps.
- **Icons:** Inline vector SVGs from a single minimal stroke family (Lucide-style 24×24 viewBox, 1.8 stroke) rendered via `src/ui/Icon.tsx`. No emoji or Unicode text characters as icons.

## `src/ui/` Component Layer

Every screen composes these styled controls (built on `nsh/base`, never restyled per screen):
- `Icon` (SVG vector icons from bundled assets)
- `Button` / `IconButton` (`primary`, `secondary`, `ghost`, `danger`, `warning`)
- `Card` (`default`, `warning`, `accent`)
- `Badge` (`neutral`, `accent`, `success`, `warning`, `recording`)
- `Input` (styled text field wrapping `nsh/base` `Input`)
- `Switch` (styled toggle wrapping `nsh/base` `Switch` with track + thumb)
- `SegmentedTabs` (wraps `nsh/base` `Tabs` / `Tab` with native sliding indicator)
- `ProgressBar` (clean determinate bar)
- `Separator` (hairline divider)

## Local Data (Home History and Saved Tab)

Transcript history and saved notes come from `<app data dir>/words.json`, owned by the Rust
`voice-core` store module (`ext/voice-core/src/store.rs`). The UI reads them on start and keeps the
same limits as the file:

- Newest first, up to 500 transcripts and 500 notes; each text is 1–20,000 characters.
- Writes are atomic (`words.json.tmp` then rename). A damaged file becomes `words.broken.json` and
the store starts empty.
- The Home screen shows **Transcript History** with Copy, Clear, inline Edit, and Delete. The
**Saved** tab shows **Saved Notes** with a new-note input and per-note inline Edit and Delete.
- The Saved tab is the third tab: Home, Languages, Saved, Upgrade, Settings.
- Everything stays on this computer. Live preview text is shown only in the app while listening and
is never saved; audio is never saved.
- The dictation shortcut, Hold to Talk, Detection Speed, Auto Language, Smart Cleanup, Audio Conditioning, Quiet Audio, Save Failed Recordings, Microphone, Auto Punctuation, and Clipboard Fallback settings are kept locally with NSH `Storage` on this computer. Learned and custom vocabulary stays in `words.json`. Diagnostics stay in memory only.

## Motion Tokens

| Token | Value | Use |
| --- | --- | --- |
| `instant` | `120ms` | Hover wash, color shift |
| `fast` | `180ms` | Press scale (`0.97`), control state |
| `base` | `240ms` | Sliding tab indicator, glyph/label swap |
| `slow` | `360ms` | Reveals, banner/card appearance |
| `settle` | `cubic-bezier(0.22, 1, 0.36, 1)` | Press settle |

## Motion Inventory

### Shared Chrome & Navigation (`src/app.tsx`)
- **Segmented tab selection:** `nsh/base` `Tabs` native sliding indicator (`indicatorClass`), `base` (240ms) ease-in-out. Reduced motion: instant.
- **Tab hover / press:** hover wash (`instant`), press opacity/scale (`fast`). Reduced motion: instant.
- **Active screen swap:** immediate mount on desktop (per Design Guides: page swaps on desktop are instant, no heavy full-window slide).
- **Escape cancel:** while a recording is active and the content view has focus, Escape cancels it. No animation. Reduced motion: unchanged.

### `HomeScreen`
- **Primary dictation button press/hover:** hover wash (`instant`), scale `0.97` (`fast`, `ease-settle`). Reduced motion: scale stays `1.0`.
- **Primary dictation icon swap (mic ↔ stop):** icon color/component switch with fade/scale transition (`base`). Reduced motion: instant.
- **StatusPill state dot:** subtle `animate-pulse` strictly while `Listening…` (recording state) or `Transcribing…`; static dot when `Idle` or `Permission Needed`. Reduced motion: `motion-reduce:animate-none`.
- **Permission warning banner:** appears/hides conditionally based on live permission check; smooth opacity transition. Reduced motion: instant.
- **Transcript Copy feedback:** button label swaps `Copy` → `Copied` with color transition (`fast`). Reduced motion: instant.
- **Hold to Talk:** when the Settings switch is on, recording starts on button press down and stops on press up. The global shortcut uses native key-down/key-up detection too: hold to record, release to finish. Press/hover visuals match the primary button. Reduced motion: scale stays `1.0`.
- **Live preview card (listening):** mounts while recording starts; preview text swaps every 1.5 s with no transition. Reduced motion: unchanged.
- **Cancel button:** ghost button shown only while listening; press scale (`fast`). Reduced motion: instant.
- **Transcript history row Polish / Prompt / Edit / Delete:** hover wash (`instant`), press scale (`fast`); inline edit input focus ring (`instant`). Polish and Prompt rewrite the row in place with no animation and show a short status card. Reduced motion: instant.
- **Status notice card:** a soft glass card above the main dictation card shows rewrite and saved-correction confirmations; it appears and hides immediately with a ghost Dismiss button. Reduced motion: unchanged.
- **Failed recording card:** a warning card appears on Home when a failed take is kept. It shows the recording length, whether audio is in memory or on this computer, and Retry / Discard buttons. Retry runs in the transcribing state; no mount animation. Reduced motion: unchanged.
- **Delivery copy popup:** an accent glass card appears when typing into the active app fails. It holds an editable text input plus Copy and Dismiss buttons; Copy copies the edited text, updates its history row, and closes the card. No mount animation. Reduced motion: unchanged.
- **Language suggestion card:** an accent glass card appears above the main dictation card when stopping a recording detects a different spoken language whose pack is missing or locked. It offers Download, Use, or Unlock and a ghost Dismiss button; no mount animation. Dismiss hides it until the next mismatched recording. Reduced motion: unchanged.
- **Drag / swipe / throw:** none.

### `SavedScreen`
- **Add note button:** press scale `0.97` (`fast`, `ease-settle`). Reduced motion: instant.
- **Note row Edit / Delete:** hover wash (`instant`), press scale (`fast`), inline edit input focus ring (`instant`). Reduced motion: instant.
- **Note list changes:** new, edited, and deleted notes appear immediately; no row animation.
- **Drag / swipe / throw:** none.

### `LanguagesScreen`
- **Language search input focus:** border and focus ring transition (`instant`). Reduced motion: instant.
- **Row hover:** subtle surface wash (`instant`). Reduced motion: instant.
- **Download progress bar:** smooth width transition (`fast`) driven by real byte-stream progress events (`0..100`). Reduced motion: instant width step.
- **Action button press (`Download` / `Use` / `Unlock` / `Delete`):** scale `0.97` (`fast`). Reduced motion: instant.
- **Drag / swipe / throw:** none.

### `UpgradeScreen`
- **License activation submit & feedback:** button disabled + spinner/status label transition (`fast`). Reduced motion: instant.
- **Status message (error / success):** conditional inline banner (`fast`). Reduced motion: instant.
- **Drag / swipe / throw:** none.

### `SettingsScreen`
- **Switches (hold to talk, auto language, launch at startup, smart cleanup, audio conditioning, quiet audio, save failed recordings, punctuation, clipboard fallback):** native `Switch` thumb glide + track color transition (`fast`). Reduced motion: instant.
- **Detection Speed tabs:** native `Tabs` sliding indicator (`base`), same control as the main tab bar; selecting Fast, Balanced, or Accurate updates the saved trade-off immediately. Reduced motion: instant.
- **ShortcutInput focus/recording:** border + focus ring highlight (`instant`). Reduced motion: instant.
- **Reset shortcut button:** ghost button shown beside the shortcut; disabled while the shortcut is already the default. Press scale (`fast`). Reduced motion: instant.
- **Reset to Defaults button:** secondary button at the end of the Dictation card; restores the default shortcut, Detection Speed, Hold to Talk, Auto Language, Launch at Startup, Smart Cleanup, Auto Punctuation, and Clipboard Fallback; disabled while every setting is already at its default. Press scale (`fast`). Reduced motion: instant.
- **Vocabulary card:** lists learned and custom word pairs with Applied / 1 of 2 uses labels, a per-row Delete button, two inline text inputs (heard phrase, correct spelling), and a disabled-when-empty Add Word button. Rows appear and disappear immediately; no animation. Reduced motion: unchanged.
- **Microphone card:** System Default plus the available input devices. The selected row shows a Selected badge; other rows show a Use button. The Refresh ghost button reloads the list immediately. Reduced motion: unchanged.
- **Diagnostics card:** shows the last 10 in-memory attempts as timing rows (Audio, Transcribe, Cleanup, Delivery, Total, OK/Failed). Rows appear immediately with no animation; no audio or text is shown. Reduced motion: unchanged.
- **Shortcut error banner:** conditional warning card above Settings when registration is refused or a saved shortcut is unavailable (`fast`). Reduced motion: instant.
- **Check for Updates status:** label + inline progress bar update (`fast`). Reduced motion: instant.
- **Drag / swipe / throw:** none.

### Voice Indicator Overlay (`src/components/VoiceIndicator.tsx`)
- **Show / hide:** a transparent, click-through, non-focusable floating overlay window opens while `dictationPhase()` is `listening` and closes on stop or cancel. No open/close animation. The live transcript bubble mounts when preview text is non-empty; the waveform pill stays at the bottom so it does not jump.
- **Position:** bottom center of the primary display's `visibleBounds` (above the Dock or taskbar), 28 pt margin, 420 × 200 pt; positioned again each time it opens.
- **Live transcript:** a glass bubble above the waveform shows the in-app live preview (same text as the Home live preview card) while listening, clamped to 4 lines and keeping the newest words visible with a leading ellipsis. It updates on the Detection Speed schedule (default every 0.6 s); the final text still goes to the active app only when dictation stops.
- **Waveform:** 9 rounded vertical bars (36 pt tall, `bg-recording`) in a pill with the same neutral liquid-glass material as the transcript bubble (`glassRegular`), sampled every 30 ms from the real microphone input level (`VoiceCore.inputLevel()`, last ~30 ms RMS mapped on a -56..-10 dBFS curve). Bar height scales from the center with fast smoothing (attack `0.85`, release `0.35`), a middle-range expansion (`pow 0.7`) and a strong phase wave; quiet input keeps a small idle wiggle. This is functional level feedback, so it keeps moving when reduced motion is requested.
- **Menu-bar / tray icon:** the small five-bar icon (`assets/tray-icon.svg`) switches to cached animated SVG frames about every 90 ms while listening (6 phases × 4 level buckets, following the same smoothed microphone level), then returns to the static icon on stop or cancel. Skipped on Windows so repeated `Tray.set` calls cannot close an open tray menu. Functional level feedback; no open/close animation.
- **Drag / swipe / throw:** none.
