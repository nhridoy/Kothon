/**
 * Central reactive store for Kothon.
 * Owns UI screen state and mirrors authoritative Rust state from `voice-core`.
 * Privacy: transcript history and notes are stored on this computer only, in
 * `<app data dir>/words.json`, owned by `voice-core` (`ext/voice-core/src/store.rs`).
 * The file is written atomically and never uploaded or logged. Audio stays in
 * memory, and live preview text is never saved. Transcribed text is never logged.
 */

import { Clipboard, signal, Storage } from "nsh";
import { Window } from "nsh/desktop";
import { APP_CONFIG } from "../config/app";
import {
  bridge,
  parseCoreError,
  type Entitlement,
  type ModelStatus,
  type Permissions,
  type RecoveryInfo,
  type StoredNote,
  type StoredTranscript,
  type VocabEntry,
} from "../services/bridge";
import {
  clearDesktopShortcuts,
  configureTrayOnlyMode,
  getLaunchAtLogin,
  registerDictationShortcut,
  setLaunchAtLogin,
  syncTrayMenu,
  updateTrayWaveform,
  type ShortcutHandlers,
} from "../services/desktop";
import {
  getInstalledVersions,
  runUpdateCheck,
  type UpdateStatus,
} from "../services/updater";
import { billing } from "../services/billing";

export type TabId = "home" | "languages" | "saved" | "upgrade" | "settings";
export type DictationPhase = "idle" | "listening" | "transcribing";
export type DetectionSpeed = "fast" | "balanced" | "accurate";

/** Trade-off presets: faster preview and final text versus stronger decoding. */
export const DETECTION_PRESETS: Record<
  DetectionSpeed,
  { previewRefreshMs: number; previewWindowSeconds: number; previewBeam: number; finalBeam: number }
> = {
  fast: { previewRefreshMs: 400, previewWindowSeconds: 6, previewBeam: 1, finalBeam: 1 },
  balanced: { previewRefreshMs: 600, previewWindowSeconds: 8, previewBeam: 1, finalBeam: 2 },
  accurate: { previewRefreshMs: 1000, previewWindowSeconds: 12, previewBeam: 2, finalBeam: 4 },
};

export type TranscriptItem = StoredTranscript;

/** Longest single recording that is kept (10 minutes). */
const MAX_RECORDING_MS = 600_000;
/** How often the voice indicator samples the microphone input level. */
const LEVEL_INTERVAL_MS = 30;
/** Number of bars in the voice input waveform. */
const VOICE_BAR_COUNT = 9;
/** Must match `MAX_TRANSCRIPTS` and `MAX_NOTES` in ext/voice-core/src/store.rs. */
const MAX_STORED_ITEMS = 500;
const HOTKEY_STORAGE_KEY = "dictation.hotkey";
const HOLD_STORAGE_KEY = "dictation.holdToTalk";
const DETECTION_SPEED_STORAGE_KEY = "dictation.detectionSpeed";
const AUTO_PUNCTUATION_STORAGE_KEY = "dictation.autoPunctuation";
const STREAMING_INJECTION_STORAGE_KEY = "dictation.streamingInjection";
const CLIPBOARD_FALLBACK_STORAGE_KEY = "dictation.clipboardFallback";
const SMART_CLEANUP_STORAGE_KEY = "dictation.smartCleanup";
const AUTO_LANGUAGE_STORAGE_KEY = "dictation.autoLanguage";
const INPUT_CONDITIONING_STORAGE_KEY = "dictation.inputConditioning";
const SAVE_FAILED_AUDIO_STORAGE_KEY = "dictation.saveFailedAudio";
const QUIET_AUDIO_STORAGE_KEY = "dictation.quietAudio";
const MICROPHONE_STORAGE_KEY = "dictation.microphone";
const TRAY_ONLY_STORAGE_KEY = "dictation.trayOnly";
const ONBOARDING_STORAGE_KEY = "onboarding.completed";

export interface DiagnosticEntry {
  time: string;
  audioMs: number;
  transcribeMs: number;
  cleanupMs: number;
  deliveryMs: number;
  totalMs: number;
  ok: boolean;
}

export const activeTab = signal<TabId>("home");
export const dictationPhase = signal<DictationPhase>("idle");
export const permissions = signal<Permissions>({ microphone: true, accessibility: true });
export const models = signal<ModelStatus[]>([]);
export const entitlement = signal<Entitlement>({
  tier: "free",
  freeModelId: APP_CONFIG.DEFAULT_FREE_MODEL_ID,
  expiresAt: null,
});
export const premiumEnabled = signal<boolean>(true);
export const downloadProgress = signal<Record<string, number>>({});
export const activeError = signal<string | null>(null);
export const transcriptHistory = signal<TranscriptItem[]>([]);
export const lastCopied = signal(false);

// Live preview while listening (in-app only)
export const livePreview = signal<string>("");

// Streaming text injection while dictating (words appear as spoken).
// Off by default: inject once on release so clipboard paste cannot race itself.
export const streamingInjection = signal<boolean>(false);

// Suggested language id when speech does not match the active model pack.
export const languageSuggestion = signal<string | null>(null);

// Short confirmation shown on Home after a rewrite or saved correction.
export const statusNotice = signal<string | null>(null);

// Failed recording kept for Retry, and the copy popup used when typing fails.
export const recoveryInfo = signal<RecoveryInfo | null>(null);
export const deliveryPopup = signal<{ id: number; text: string } | null>(null);

// Small menu-bar panel (click-away to hide).
export const panelOpen = signal<boolean>(false);

// Whether the main window is currently open.
export const mainWindowOpen = signal<boolean>(false);
// Whether the main window is mounted (kept alive across hide/show).
export const mainWindowMounted = signal<boolean>(false);

// Tray-only mode: keep the app in the menu bar / system tray.
export const trayOnly = signal<boolean>(true);

// First-run onboarding.
export const onboardingOpen = signal<boolean>(false);

// Last 10 timing attempts, kept in memory only (no audio or text).
export const diagnostics = signal<DiagnosticEntry[]>([]);

// Learned and custom word pairs, loaded from words.json.
export const vocabulary = signal<VocabEntry[]>([]);
export const vocabDraftFrom = signal<string>("");
export const vocabDraftTo = signal<string>("");

// Voice input indicator: smoothed input level and animated waveform bars.
export const voiceLevel = signal<number>(0);
export const voiceBars = signal<number[]>(idleBars());

// Transcript history and saved notes are loaded from words.json on start and
// updated through the voice-core store API. Both lists stay newest first.
export const notes = signal<StoredNote[]>([]);
export const draftNote = signal<string>("");
export const editingNoteId = signal<number | null>(null);
export const editingNoteText = signal<string>("");
export const editingTranscriptId = signal<number | null>(null);
export const editingTranscriptText = signal<string>("");

// Settings state
export const hotkey = signal<string>(APP_CONFIG.DEFAULT_HOTKEY);
export const holdToTalk = signal<boolean>(true);
export const detectionSpeed = signal<DetectionSpeed>("balanced");
export const launchAtStartup = signal<boolean>(false);
export const autoPunctuation = signal<boolean>(true);
export const smartCleanup = signal<boolean>(true);
export const autoLanguage = signal<boolean>(true);
export const inputConditioning = signal<boolean>(true);
export const saveFailedAudio = signal<boolean>(false);
export const quietAudio = signal<boolean>(false);
export const selectedMicrophone = signal<string>("");
export const inputDevices = signal<string[]>([]);
export const clipboardFallback = signal<boolean>(true);
export const updateStatus = signal<UpdateStatus>({ kind: "idle", label: "" });
export const installedVersions = signal(getInstalledVersions());

let progressUnsub: (() => void) | null = null;
let initialized = false;
let previewTimer: ReturnType<typeof setTimeout> | null = null;
let levelTimer: ReturnType<typeof setInterval> | null = null;
let maxTimer: ReturnType<typeof setTimeout> | null = null;
let previewBusy = false;
let previewGeneration = 0;
let streamedText = "";
let streamedAny = false;
let smoothedLevel = 0;
let levelPhase = 0;
/** True while the hold-to-talk button or global hotkey is held down. */
let holdDown = false;

function idleBars(): number[] {
  return Array.from({ length: VOICE_BAR_COUNT }, (_, i) => 0.09 + 0.05 * Math.abs(Math.sin(i * 1.15)));
}

async function loadSetting(key: string): Promise<string | null> {
  try {
    return await Storage.getItem(key);
  } catch {
    return null;
  }
}

async function saveSetting(key: string, value: string): Promise<void> {
  try {
    await Storage.setItem(key, value);
  } catch {
    // Keep the in-memory value when storage is unavailable.
  }
}

function formatTime(d: Date): string {
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `${hh}:${mm}`;
}

function formatClock(d: Date): string {
  const ss = String(d.getSeconds()).padStart(2, "0");
  return `${formatTime(d)}:${ss}`;
}

function recordDiagnostic(entry: DiagnosticEntry): void {
  diagnostics.update((items) => [entry, ...items].slice(0, 10));
}

export function activeModel(): ModelStatus | undefined {
  return models().find((m) => m.active) ?? models().find((m) => m.downloaded);
}

export function formatBytes(bytes: number): string {
  if (!bytes || bytes <= 0) return "Size pending";
  const mib = bytes / (1024 * 1024);
  return `${mib.toFixed(1)} MiB`;
}

export function formatDuration(ms: number): string {
  const secs = Math.max(0.1, ms / 1000);
  return `${secs.toFixed(1)}s`;
}

function desktopCallbacks() {
  return {
    onToggleDictation: () => {
      void toggleDictation();
    },
    onOpenSettings: () => {
      mainWindowMounted.set(true);
      mainWindowOpen.set(true);
      activeTab.set("settings");
      setTimeout(() => {
        try {
          const win = Window.get("main");
          win?.show();
          win?.focus();
        } catch {
          // The window may still be opening.
        }
      }, 0);
    },
    onCheckUpdates: () => {
      mainWindowMounted.set(true);
      mainWindowOpen.set(true);
      activeTab.set("settings");
      void checkForUpdates();
      setTimeout(() => {
        try {
          const win = Window.get("main");
          win?.show();
          win?.focus();
        } catch {
          // Ignore.
        }
      }, 0);
    },
    onCopyLastTranscript: () => {
      void copyLatestTranscriptToClipboard();
    },
    onFixAccessibility: () => {
      activeTab.set("settings");
      void requestAccessibilityPermission();
      statusNotice.set(
        "Requested Accessibility access. If the warning stays, remove Kothon from System Settings > Privacy & Security > Accessibility and add it again."
      );
    },
    onShowPanel: () => {
      panelOpen.set(!panelOpen());
    },
  };
}

/** Copies the newest transcript to the clipboard (used by the tray menu). */
export async function copyLatestTranscriptToClipboard(): Promise<void> {
  const latest = transcriptHistory()[0];
  if (!latest) {
    statusNotice.set("No transcript to copy yet.");
    return;
  }
  try {
    await Clipboard.writeText(latest.text);
    lastCopied.set(true);
    setTimeout(() => lastCopied.set(false), 1800);
    statusNotice.set("Copied the latest transcript.");
  } catch (err) {
    activeError.set(err instanceof Error ? err.message : "Clipboard is unavailable.");
  }
}

export async function refreshPermissions(): Promise<void> {
  try {
    permissions.set(bridge.getPermissions());
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export async function requestPermissions(): Promise<void> {
  activeError.set(null);
  try {
    const next = bridge.requestPermissions();
    permissions.set(next);
    if (!next.microphone || !next.accessibility) {
      for (const delay of [1000, 3000, 8000]) {
        setTimeout(() => void refreshPermissions(), delay);
      }
    }
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export async function requestMicrophonePermission(): Promise<void> {
  activeError.set(null);
  try {
    const next = bridge.requestMicrophonePermission();
    permissions.set(next);
    if (!next.microphone) {
      for (const delay of [1000, 3000, 8000]) {
        setTimeout(() => void refreshPermissions(), delay);
      }
    }
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export async function requestAccessibilityPermission(): Promise<void> {
  activeError.set(null);
  try {
    const next = bridge.requestAccessibilityPermission();
    permissions.set(next);
    if (!next.accessibility) {
      for (const delay of [1000, 3000, 8000]) {
        setTimeout(() => void refreshPermissions(), delay);
      }
    }
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export async function refreshModels(): Promise<void> {
  try {
    models.set(await bridge.listModels());
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export function refreshEntitlement(): void {
  try {
    entitlement.set(billing.getEntitlement());
  } catch {
    // Keep default free tier if secure storage is unavailable in headless mode.
  }
}

export async function refreshHistoryAndNotes(): Promise<void> {
  try {
    transcriptHistory.set(await bridge.listTranscripts());
  } catch {
    transcriptHistory.set([]);
  }
  try {
    notes.set(await bridge.listNotes());
  } catch {
    notes.set([]);
  }
}

export async function initStore(): Promise<void> {
  if (initialized) return;
  initialized = true;

  try {
    premiumEnabled.set(bridge.premiumEnabled());
  } catch {
    // Keep premium gating on if the native module has no flag.
  }

  if (!progressUnsub) {
    progressUnsub = bridge.onDownloadProgress(({ id, percent }) => {
      downloadProgress.update((prev) => ({ ...prev, [id]: percent }));
    });
  }

  const savedHotkey = await loadSetting(HOTKEY_STORAGE_KEY);
  if (savedHotkey && savedHotkey.trim()) {
    hotkey.set(savedHotkey.trim());
  }
  const savedHold = await loadSetting(HOLD_STORAGE_KEY);
  if (savedHold === "false") {
    holdToTalk.set(false);
  }
  const savedDetection = await loadSetting(DETECTION_SPEED_STORAGE_KEY);
  if (savedDetection === "fast" || savedDetection === "balanced" || savedDetection === "accurate") {
    detectionSpeed.set(savedDetection);
  }
  const savedAutoPunctuation = await loadSetting(AUTO_PUNCTUATION_STORAGE_KEY);
  if (savedAutoPunctuation === "false") {
    autoPunctuation.set(false);
  }
  const savedStreaming = await loadSetting(STREAMING_INJECTION_STORAGE_KEY);
  if (savedStreaming === "true") {
    streamingInjection.set(true);
  }
  const savedClipboardFallback = await loadSetting(CLIPBOARD_FALLBACK_STORAGE_KEY);
  if (savedClipboardFallback === "false") {
    clipboardFallback.set(false);
  }
  const savedSmartCleanup = await loadSetting(SMART_CLEANUP_STORAGE_KEY);
  if (savedSmartCleanup === "false") {
    smartCleanup.set(false);
  }
  const savedAutoLanguage = await loadSetting(AUTO_LANGUAGE_STORAGE_KEY);
  if (savedAutoLanguage === "false") {
    autoLanguage.set(false);
  }
  const savedConditioning = await loadSetting(INPUT_CONDITIONING_STORAGE_KEY);
  if (savedConditioning === "false") {
    inputConditioning.set(false);
  }
  const savedFailedAudio = await loadSetting(SAVE_FAILED_AUDIO_STORAGE_KEY);
  if (savedFailedAudio === "true") {
    saveFailedAudio.set(true);
  }
  const savedQuietAudio = await loadSetting(QUIET_AUDIO_STORAGE_KEY);
  if (savedQuietAudio === "true") {
    quietAudio.set(true);
  }
  const savedMic = await loadSetting(MICROPHONE_STORAGE_KEY);
  if (savedMic) {
    selectedMicrophone.set(savedMic);
  }

  launchAtStartup.set(await getLaunchAtLogin());
  refreshEntitlement();
  await refreshPermissions();
  // Keep permission state in sync after the user grants access in the system
  // prompt or in System Settings, even if the app stays open. Poll while any
  // permission is still missing so the card disappears once access is granted.
  setInterval(() => {
    if (!permissions().microphone || !permissions().accessibility) {
      void refreshPermissions();
    }
  }, 2000);
  await refreshModels();

  // Auto-download the default free language pack on first run.
  if (!models().some((m) => m.downloaded)) {
    const target = APP_CONFIG.DEFAULT_FREE_MODEL_ID;
    const entry = models().find((m) => m.id === target);
    if (entry && !entry.downloaded) {
      void downloadModelById(target);
    }
  }

  const savedTrayOnly = await loadSetting(TRAY_ONLY_STORAGE_KEY);
  if (savedTrayOnly === "true") {
    trayOnly.set(true);
  } else if (savedTrayOnly === "false") {
    trayOnly.set(false);
  }
  configureTrayOnlyMode(trayOnly());
  if (trayOnly()) {
    mainWindowMounted.set(false);
    mainWindowOpen.set(false);
  } else {
    mainWindowMounted.set(true);
    mainWindowOpen.set(true);
  }

  const onboardingDone = await loadSetting(ONBOARDING_STORAGE_KEY);
  if (onboardingDone !== "true") {
    onboardingOpen.set(true);
    mainWindowMounted.set(true);
    mainWindowOpen.set(true);
  }

  await refreshHistoryAndNotes();
  await refreshVocabulary();
  try {
    bridge.setQuietAudio(quietAudio());
  } catch {
    // Quiet Audio is unavailable on some platforms.
  }
  try {
    bridge.setInputDevice(selectedMicrophone() || null);
  } catch {
    // Device selection is optional.
  }
  refreshInputDevices();
  await refreshRecovery();

  syncTrayMenu(false, desktopCallbacks());
  const registered = await applyShortcutRegistration();
  if (!registered && hotkey() !== APP_CONFIG.DEFAULT_HOTKEY) {
    // A saved shortcut can be taken by another app later: fall back to the default.
    const saved = hotkey();
    hotkey.set(APP_CONFIG.DEFAULT_HOTKEY);
    const fallbackOk = await applyShortcutRegistration();
    activeError.set(
      fallbackOk
        ? `Shortcut "${saved}" is unavailable. Using the default shortcut.`
        : `Shortcut "${saved}" is unavailable. Choose another shortcut in Settings.`
    );
  }
}

function shortcutHandlers(): ShortcutHandlers {
  return {
    onPress: () => {
      if (holdToTalk()) {
        void beginHold();
      } else {
        void toggleDictation();
      }
    },
    onRelease: () => {
      if (holdToTalk()) {
        void endHold();
      }
    },
  };
}

/** Registers the hotkey in toggle mode, or native key-down/key-up hold mode. */
async function applyShortcutRegistration(): Promise<boolean> {
  return registerDictationShortcut(hotkey(), shortcutHandlers(), holdToTalk());
}

export function disposeStore(): void {
  stopPreviewLoop();
  clearDesktopShortcuts();
  if (progressUnsub) {
    progressUnsub();
    progressUnsub = null;
  }
}

export async function downloadModelById(id: string): Promise<void> {
  activeError.set(null);
  downloadProgress.update((prev) => ({ ...prev, [id]: 1 }));
  try {
    await bridge.downloadModel(id);
    await refreshModels();
    refreshEntitlement();
  } catch (err) {
    const parsed = parseCoreError(err);
    activeError.set(parsed.message);
    if (parsed.code === "LICENSE_REQUIRED") {
      activeTab.set("upgrade");
    }
  } finally {
    downloadProgress.update((prev) => {
      const next = { ...prev };
      delete next[id];
      return next;
    });
  }
}

export async function useModelById(id: string): Promise<void> {
  activeError.set(null);
  try {
    await bridge.setActiveModel(id);
    await refreshModels();
    if (languageSuggestion() === id) {
      languageSuggestion.set(null);
    }
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

/** Hides the language suggestion card until another mismatch is detected. */
export function dismissLanguageSuggestion(): void {
  languageSuggestion.set(null);
}

export async function deleteModelById(id: string): Promise<void> {
  activeError.set(null);
  try {
    await bridge.deleteModel(id);
    await refreshModels();
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export async function refreshVocabulary(): Promise<void> {
  try {
    vocabulary.set(await bridge.listVocabulary());
  } catch {
    // Keep the current list if the native store is unavailable.
  }
}

/** Adds a custom word pair that applies immediately. */
export async function addVocabularyPhrase(from: string, to: string): Promise<void> {
  activeError.set(null);
  try {
    vocabulary.set(await bridge.addVocabulary(from.trim(), to.trim(), true));
    vocabDraftFrom.set("");
    vocabDraftTo.set("");
    statusNotice.set(`Saved correction: “${from.trim()}” → “${to.trim()}”.`);
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

/** Removes one learned or custom vocabulary pair. */
export async function deleteVocabularyPhrase(from: string): Promise<void> {
  activeError.set(null);
  try {
    vocabulary.set(await bridge.deleteVocabulary(from));
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export function dismissNotice(): void {
  statusNotice.set(null);
}

/** Reloads the available microphone names. */
export function refreshInputDevices(): void {
  try {
    inputDevices.set(bridge.listInputDevices());
  } catch {
    inputDevices.set([]);
  }
}

/** Saves the selected microphone name; empty uses the system default. */
export async function updateInputDevice(name: string | null): Promise<void> {
  activeError.set(null);
  const next = name?.trim() ?? "";
  selectedMicrophone.set(next);
  try {
    bridge.setInputDevice(next || null);
    await saveSetting(MICROPHONE_STORAGE_KEY, next);
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

/** Saves the Noise Suppression & Auto Gain switch. */
export async function updateInputConditioning(enabled: boolean): Promise<void> {
  inputConditioning.set(enabled);
  await saveSetting(INPUT_CONDITIONING_STORAGE_KEY, enabled ? "true" : "false");
}

/** Saves the Save Failed Recordings switch. */
export async function updateSaveFailedAudio(enabled: boolean): Promise<void> {
  saveFailedAudio.set(enabled);
  await saveSetting(SAVE_FAILED_AUDIO_STORAGE_KEY, enabled ? "true" : "false");
}

/** Saves the Quiet Audio switch and updates the native ducking state. */
export async function updateQuietAudio(enabled: boolean): Promise<void> {
  quietAudio.set(enabled);
  try {
    bridge.setQuietAudio(enabled);
  } catch {
    // Quiet Audio is unavailable on some platforms.
  }
  await saveSetting(QUIET_AUDIO_STORAGE_KEY, enabled ? "true" : "false");
}

/** Loads info about a kept failed recording (from memory or local recovery file). */
export async function refreshRecovery(): Promise<void> {
  try {
    recoveryInfo.set(await bridge.getRecovery());
  } catch {
    recoveryInfo.set(null);
  }
}

/** Retries the kept failed recording. It saves the text and copies it; it never pastes. */
export async function retryRecovery(): Promise<void> {
  if (dictationPhase() !== "idle") return;
  activeError.set(null);
  dictationPhase.set("transcribing");
  const startedAt = Date.now();
  try {
    const result = await bridge.retryRecovery(
      DETECTION_PRESETS[detectionSpeed()].finalBeam,
      smartCleanup(),
      autoPunctuation(),
      autoLanguage()
    );
    const transcribeMs = result.transcribeMs ?? 0;
    const cleanupMs = result.cleanupMs ?? 0;
    if (!result.text.trim() && result.detectedLanguage) {
      languageSuggestion.set(result.detectedLanguage);
    } else {
      languageSuggestion.set(null);
      const cleaned = normalizeTranscript(result.text);
      if (cleaned) {
        let copied = false;
        try {
          await Clipboard.writeText(cleaned);
          copied = true;
        } catch {
          copied = false;
        }
        const timestamp = formatTime(new Date());
        try {
          const saved = await bridge.saveTranscript(cleaned, result.durationMs, "preview", timestamp);
          transcriptHistory.update((items) => [saved, ...items].slice(0, MAX_STORED_ITEMS));
        } catch {
          const fallback: TranscriptItem = {
            id: Date.now(),
            text: cleaned,
            durationMs: result.durationMs,
            method: "preview",
            timestamp,
          };
          transcriptHistory.update((items) => [fallback, ...items].slice(0, MAX_STORED_ITEMS));
        }
        statusNotice.set(
          copied
            ? "Recovered transcript copied to clipboard and saved to history."
            : "Recovered transcript saved to history."
        );
      }
    }
    recordDiagnostic({
      time: formatClock(new Date()),
      audioMs: result.durationMs,
      transcribeMs,
      cleanupMs,
      deliveryMs: 0,
      totalMs: Date.now() - startedAt,
      ok: true,
    });
  } catch (err) {
    activeError.set(parseCoreError(err).message);
    recordDiagnostic({
      time: formatClock(new Date()),
      audioMs: 0,
      transcribeMs: 0,
      cleanupMs: 0,
      deliveryMs: 0,
      totalMs: Date.now() - startedAt,
      ok: false,
    });
  } finally {
    await refreshRecovery();
    dictationPhase.set("idle");
  }
}

/** Deletes the kept failed recording from memory and disk. */
export async function discardRecovery(): Promise<void> {
  activeError.set(null);
  try {
    await bridge.discardRecovery();
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
  recoveryInfo.set(null);
}

/** Updates the editable text in the copy popup. */
export function updateDeliveryPopupText(text: string): void {
  const popup = deliveryPopup();
  if (popup) {
    deliveryPopup.set({ ...popup, text });
  }
}

/** Copies the popup text, updates its history row, and closes the popup. */
export async function copyDeliveryPopup(): Promise<void> {
  const popup = deliveryPopup();
  if (!popup) return;
  try {
    await Clipboard.writeText(popup.text);
  } catch (err) {
    activeError.set(err instanceof Error ? err.message : "Clipboard is unavailable.");
    return;
  }
  const item = transcriptHistory().find((entry) => entry.id === popup.id);
  if (item && item.text !== popup.text) {
    try {
      await bridge.updateTranscript(popup.id, popup.text);
      transcriptHistory.update((items) =>
        items.map((entry) => (entry.id === popup.id ? { ...entry, text: popup.text } : entry))
      );
    } catch {
      // The copied text is still on the clipboard if saving fails.
    }
  }
  lastCopied.set(true);
  setTimeout(() => lastCopied.set(false), 1800);
  deliveryPopup.set(null);
  statusNotice.set("Copied transcript to clipboard.");
}

/** Rewrites one saved transcript locally as a polished text or a prompt. */
export async function rewriteTranscriptItem(
  item: TranscriptItem,
  mode: "polish" | "prompt"
): Promise<void> {
  activeError.set(null);
  try {
    const rewritten = (await bridge.rewriteText(item.text, mode)).trim();
    if (!rewritten) return;
    await bridge.updateTranscript(item.id, rewritten);
    transcriptHistory.update((items) =>
      items.map((entry) => (entry.id === item.id ? { ...entry, text: rewritten } : entry))
    );
    statusNotice.set(
      mode === "polish"
        ? "Polished the transcript."
        : "Built a prompt from the transcript."
    );
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

function normalizeTranscript(text: string): string {
  const trimmed = text.trim();
  if (!trimmed) return "";
  if (!autoPunctuation()) return trimmed;
  const first = trimmed.charAt(0).toUpperCase() + trimmed.slice(1);
  return /[.!?。？！]$/.test(first) ? first : `${first}.`;
}

function stopPreviewLoop(): void {
  if (previewTimer !== null) {
    clearTimeout(previewTimer);
    previewTimer = null;
  }
  if (levelTimer !== null) {
    clearInterval(levelTimer);
    levelTimer = null;
  }
  if (maxTimer !== null) {
    clearTimeout(maxTimer);
    maxTimer = null;
  }
  previewGeneration += 1;
  previewBusy = false;
  smoothedLevel = 0;
  levelPhase = 0;
  voiceLevel.set(0);
  voiceBars.set(idleBars());
}

function startLevelLoop(): void {
  smoothedLevel = 0;
  levelPhase = 0;
  voiceLevel.set(0);
  voiceBars.set(idleBars());
  levelTimer = setInterval(() => {
    if (dictationPhase() !== "listening") return;
    let raw = 0;
    try {
      raw = bridge.inputLevel();
    } catch {
      raw = 0;
    }
    raw = Math.max(0, Math.min(1, raw));
    // Fast attack and quick release so bars jump on syllables and fall back smoothly.
    const gain = raw > smoothedLevel ? 0.85 : 0.35;
    smoothedLevel += (raw - smoothedLevel) * gain;
    // Expand the middle of the range so normal speech moves the bars a lot.
    const drive = Math.pow(smoothedLevel, 0.7);
    levelPhase += 0.85;
    const center = (VOICE_BAR_COUNT - 1) / 2;
    const next = Array.from({ length: VOICE_BAR_COUNT }, (_, i) => {
      const distance = Math.abs(i - center) / center;
      const shape = 1 - 0.32 * distance;
      const wave =
        0.3 + 0.7 * Math.abs(Math.sin(levelPhase + i * 1.05 + distance * 1.8));
      const idle =
        0.08 + 0.04 * Math.abs(Math.sin(levelPhase * 0.7 + i * 1.15));
      const amplitude = idle + drive * 0.92 * shape * wave;
      return Math.max(0.07, Math.min(1, amplitude));
    });
    voiceLevel.set(smoothedLevel);
    voiceBars.set(next);
    updateTrayWaveform(smoothedLevel);
  }, LEVEL_INTERVAL_MS);
}

function schedulePreviewTick(): void {
  if (dictationPhase() !== "listening") return;
  const preset = DETECTION_PRESETS[detectionSpeed()];
  previewTimer = setTimeout(() => {
    if (dictationPhase() !== "listening") return;
    if (!previewBusy) {
      previewBusy = true;
      const generation = previewGeneration;
      const active = DETECTION_PRESETS[detectionSpeed()];
      const runStreaming = streamingInjection();
      const task = runStreaming
        ? bridge.transcribeCurrentDictation(active.previewBeam)
        : bridge.previewDictation(active.previewWindowSeconds, active.previewBeam);
      task
        .then((text) => {
          if (dictationPhase() !== "listening" || generation !== previewGeneration) return;
          const current = text.trim();
          livePreview.set(current);
          if (runStreaming && current) {
            let suffix = "";
            if (!streamedText) {
              suffix = current;
            } else if (current.startsWith(streamedText)) {
              suffix = current.slice(streamedText.length).trimStart();
            } else {
              // Fall back to the longest common prefix so we never duplicate.
              let i = 0;
              const max = Math.min(streamedText.length, current.length);
              while (i < max && streamedText.charAt(i) === current.charAt(i)) i += 1;
              suffix = current.slice(i).trimStart();
            }
            if (suffix) {
              try {
                bridge.injectText(suffix, clipboardFallback());
                streamedAny = true;
              } catch {
                // Injection failures must not interrupt the recording.
              }
            }
            streamedText = current;
          }
        })
        .catch(() => {
          // A preview failure must never interrupt the recording.
        })
        .finally(() => {
          if (generation === previewGeneration) previewBusy = false;
        });
    }
    schedulePreviewTick();
  }, preset.previewRefreshMs);
}

function startPreviewLoop(): void {
  stopPreviewLoop();
  livePreview.set("");
  streamedText = "";
  streamedAny = false;
  startLevelLoop();
  schedulePreviewTick();
  maxTimer = setTimeout(() => {
    if (dictationPhase() === "listening") {
      void toggleDictation();
    }
  }, MAX_RECORDING_MS);
}

export async function toggleDictation(): Promise<void> {
  activeError.set(null);
  const phase = dictationPhase();

  if (phase === "transcribing") return;

  if (phase === "idle") {
    await refreshPermissions();
    if (!permissions().microphone) {
      activeError.set("Microphone access is needed before dictating. Grant it in the permission card above.");
      return;
    }
    if (!activeModel()) {
      activeError.set("Download a language pack first in the Languages tab.");
      activeTab.set("languages");
      return;
    }
    try {
      languageSuggestion.set(null);
      statusNotice.set(null);
      deliveryPopup.set(null);
      bridge.startDictation();
      dictationPhase.set("listening");
      syncTrayMenu(true, desktopCallbacks());
      startPreviewLoop();
    } catch (err) {
      activeError.set(parseCoreError(err).message);
    }
    return;
  }

  // Listening -> Transcribing
  stopPreviewLoop();
  livePreview.set("");
  dictationPhase.set("transcribing");
  syncTrayMenu(false, desktopCallbacks());
  const stopStartedAt = Date.now();
  try {
    const result = await bridge.stopDictation(
      DETECTION_PRESETS[detectionSpeed()].finalBeam,
      smartCleanup(),
      autoPunctuation(),
      autoLanguage(),
      inputConditioning(),
      saveFailedAudio()
    );
    if (!result.text.trim() && result.detectedLanguage) {
      // Spoken language differs from the active pack and is not installed yet.
      languageSuggestion.set(result.detectedLanguage);
    } else {
      languageSuggestion.set(null);
    }

    // Local voice commands: "correct X to Y", "polish that", "prompt that".
    const commandRaw = result.text.trim().replace(/[.!?]+$/, "");
    const commandLower = commandRaw.toLowerCase();
    let commandHandled = false;
    if (commandLower.startsWith("correct ") && commandLower.includes(" to ")) {
      const from = commandRaw.slice(8, commandLower.indexOf(" to ")).trim();
      const to = commandRaw.slice(commandLower.indexOf(" to ") + 4).trim();
      if (from && to) {
        try {
          vocabulary.set(await bridge.addVocabulary(from, to, true));
          statusNotice.set(`Saved correction: “${from}” → “${to}”.`);
          commandHandled = true;
        } catch (err) {
          activeError.set(parseCoreError(err).message);
        }
      }
    } else if (commandLower === "polish that" || commandLower === "prompt that") {
      const latestItem = transcriptHistory()[0];
      const mode = commandLower === "polish that" ? "polish" : "prompt";
      if (latestItem) {
        try {
          const rewritten = (await bridge.rewriteText(latestItem.text, mode)).trim();
          if (rewritten) {
            await bridge.updateTranscript(latestItem.id, rewritten);
            transcriptHistory.update((items) =>
              items.map((entry) =>
                entry.id === latestItem.id ? { ...entry, text: rewritten } : entry
              )
            );
            statusNotice.set(
              mode === "polish"
                ? "Polished the latest transcript."
                : "Built a prompt from the latest transcript."
            );
          }
        } catch (err) {
          activeError.set(parseCoreError(err).message);
        }
      } else {
        statusNotice.set("No transcript to rewrite yet.");
      }
      commandHandled = true;
    }

    const cleaned = normalizeTranscript(result.text);
    let deliveryFailed = false;
    let deliveryMs = 0;
    if (!commandHandled && cleaned) {
      let method: "unicode" | "clipboard" | "preview" = "preview";
      const deliveryStarted = Date.now();
      try {
        if (streamedAny) {
          // Only type the part that streaming did not already type.
          let suffix = "";
          if (cleaned.startsWith(streamedText)) {
            suffix = cleaned.slice(streamedText.length).trimStart();
          }
          if (suffix) {
            const injected = bridge.injectText(suffix, clipboardFallback());
            method = injected.method;
          } else {
            method = "preview";
            try {
              await Clipboard.writeText(cleaned);
            } catch {
              // Clipboard is best-effort here.
            }
          }
        } else {
          const injected = bridge.injectText(cleaned, clipboardFallback());
          method = injected.method;
        }
      } catch {
        method = "preview";
        deliveryFailed = true;
      }
      deliveryMs = Date.now() - deliveryStarted;
      const timestamp = formatTime(new Date());
      let savedId = 0;
      try {
        const saved = await bridge.saveTranscript(cleaned, result.durationMs, method, timestamp);
        savedId = saved.id;
        transcriptHistory.update((items) => [saved, ...items].slice(0, MAX_STORED_ITEMS));
      } catch {
        // The transcript still shows in memory if words.json cannot be written.
        const fallback: TranscriptItem = {
          id: Date.now(),
          text: cleaned,
          durationMs: result.durationMs,
          method,
          timestamp,
        };
        savedId = fallback.id;
        transcriptHistory.update((items) => [fallback, ...items].slice(0, MAX_STORED_ITEMS));
      }
      if (deliveryFailed) {
        deliveryPopup.set({ id: savedId, text: cleaned });
        statusNotice.set("Typing failed. Edit and copy your text below, or paste it from the clipboard.");
      }
    }
    recordDiagnostic({
      time: formatClock(new Date()),
      audioMs: result.durationMs,
      transcribeMs: result.transcribeMs ?? 0,
      cleanupMs: result.cleanupMs ?? 0,
      deliveryMs,
      totalMs: Date.now() - stopStartedAt,
      ok: true,
    });
  } catch (err) {
    activeError.set(parseCoreError(err).message);
    recordDiagnostic({
      time: formatClock(new Date()),
      audioMs: 0,
      transcribeMs: 0,
      cleanupMs: 0,
      deliveryMs: 0,
      totalMs: Date.now() - stopStartedAt,
      ok: false,
    });
    await refreshRecovery();
  } finally {
    dictationPhase.set("idle");
  }
}

/** Hold-to-talk: starts listening while the button or global hotkey is held down. */
export async function beginHold(): Promise<void> {
  holdDown = true;
  if (dictationPhase() === "idle") {
    await toggleDictation();
  }
  // The key or button can be released while permissions are checked.
  if (!holdDown && dictationPhase() === "listening") {
    await toggleDictation();
  }
}

/** Hold-to-talk: stops listening when the button or global hotkey is released. */
export async function endHold(): Promise<void> {
  holdDown = false;
  if (dictationPhase() === "listening") {
    await toggleDictation();
  }
}

/** Cancels the active recording and throws the audio away. */
export function cancelDictation(): void {
  if (dictationPhase() !== "listening") return;
  stopPreviewLoop();
  holdDown = false;
  try {
    bridge.cancelDictation();
  } catch {
    // Recording state is cleared below either way.
  }
  livePreview.set("");
  streamedText = "";
  streamedAny = false;
  dictationPhase.set("idle");
  syncTrayMenu(false, desktopCallbacks());
}

export async function clearTranscripts(): Promise<void> {
  activeError.set(null);
  try {
    await bridge.clearTranscripts();
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
  transcriptHistory.set([]);
  lastCopied.set(false);
  editingTranscriptId.set(null);
  editingTranscriptText.set("");
}

export async function deleteTranscript(id: number): Promise<void> {
  activeError.set(null);
  try {
    await bridge.deleteTranscript(id);
  } catch (err) {
    activeError.set(parseCoreError(err).message);
    return;
  }
  transcriptHistory.update((items) => items.filter((item) => item.id !== id));
}

export function startEditTranscript(item: TranscriptItem): void {
  editingTranscriptId.set(item.id);
  editingTranscriptText.set(item.text);
}

export function cancelEditTranscript(): void {
  editingTranscriptId.set(null);
  editingTranscriptText.set("");
}

export async function commitEditTranscript(): Promise<void> {
  const id = editingTranscriptId();
  const text = editingTranscriptText().trim();
  if (id === null || !text) return;
  activeError.set(null);
  const previous = transcriptHistory().find((item) => item.id === id)?.text ?? "";
  try {
    await bridge.updateTranscript(id, text);
  } catch (err) {
    activeError.set(parseCoreError(err).message);
    return;
  }
  if (previous && previous !== text) {
    try {
      vocabulary.set(await bridge.learnVocabulary(previous, text));
    } catch {
      // Learning is best-effort and must not block saving an edit.
    }
  }
  transcriptHistory.update((items) =>
    items.map((item) => (item.id === id ? { ...item, text } : item))
  );
  editingTranscriptId.set(null);
  editingTranscriptText.set("");
}

export async function addNote(): Promise<void> {
  const text = draftNote().trim();
  if (!text) return;
  activeError.set(null);
  try {
    const saved = await bridge.saveNote(text, null);
    notes.update((items) => [saved, ...items].slice(0, MAX_STORED_ITEMS));
    draftNote.set("");
  } catch (err) {
    activeError.set(parseCoreError(err).message);
  }
}

export function startEditNote(note: StoredNote): void {
  editingNoteId.set(note.id);
  editingNoteText.set(note.text);
}

export function cancelEditNote(): void {
  editingNoteId.set(null);
  editingNoteText.set("");
}

export async function commitEditNote(): Promise<void> {
  const id = editingNoteId();
  const text = editingNoteText().trim();
  if (id === null || !text) return;
  activeError.set(null);
  try {
    const updated = await bridge.saveNote(text, id);
    notes.update((items) => items.map((item) => (item.id === id ? updated : item)));
  } catch (err) {
    activeError.set(parseCoreError(err).message);
    return;
  }
  editingNoteId.set(null);
  editingNoteText.set("");
}

export async function deleteNoteById(id: number): Promise<void> {
  activeError.set(null);
  try {
    await bridge.deleteNote(id);
  } catch (err) {
    activeError.set(parseCoreError(err).message);
    return;
  }
  notes.update((items) => items.filter((item) => item.id !== id));
}

export async function updateHotkey(next: string): Promise<void> {
  activeError.set(null);
  const ok = await registerDictationShortcut(
    next,
    shortcutHandlers(),
    holdToTalk()
  );
  if (next && !ok) {
    // Keep the previous shortcut active if the new one was refused.
    await applyShortcutRegistration();
    activeError.set(`Shortcut "${next}" is unavailable or already used by another app.`);
    return;
  }
  hotkey.set(next);
  await saveSetting(HOTKEY_STORAGE_KEY, next);
}

/** Restores the default dictation shortcut and registers it. */
export async function resetHotkey(): Promise<void> {
  await updateHotkey(APP_CONFIG.DEFAULT_HOTKEY);
}

/** Turns hold-to-talk on or off and re-registers the global shortcut for the new mode. */
export async function updateHoldToTalk(enabled: boolean): Promise<void> {
  if (holdToTalk() === enabled) return;
  activeError.set(null);
  const previous = holdToTalk();
  holdToTalk.set(enabled);
  const ok = await applyShortcutRegistration();
  if (!ok) {
    holdToTalk.set(previous);
    await applyShortcutRegistration();
    activeError.set(
      "Hold to Talk is not available for this shortcut on this system."
    );
    return;
  }
  await saveSetting(HOLD_STORAGE_KEY, enabled ? "true" : "false");
}

/** Saves the detection speed preset and uses it for preview and final text. */
export async function updateDetectionSpeed(speed: DetectionSpeed): Promise<void> {
  if (detectionSpeed() === speed) return;
  detectionSpeed.set(speed);
  await saveSetting(DETECTION_SPEED_STORAGE_KEY, speed);
}

/** Saves the Auto Punctuation switch and uses it for the next result. */
export async function updateAutoPunctuation(enabled: boolean): Promise<void> {
  autoPunctuation.set(enabled);
  await saveSetting(AUTO_PUNCTUATION_STORAGE_KEY, enabled ? "true" : "false");
}

/** Saves the Smart Cleanup switch and uses it for the next result. */
export async function updateSmartCleanup(enabled: boolean): Promise<void> {
  smartCleanup.set(enabled);
  await saveSetting(SMART_CLEANUP_STORAGE_KEY, enabled ? "true" : "false");
}

/** Saves the Auto Language switch and uses it for the next result. */
export async function updateAutoLanguage(enabled: boolean): Promise<void> {
  autoLanguage.set(enabled);
  await saveSetting(AUTO_LANGUAGE_STORAGE_KEY, enabled ? "true" : "false");
}

/** Saves the Clipboard Fallback switch and uses it for the next result. */
export async function updateClipboardFallback(enabled: boolean): Promise<void> {
  clipboardFallback.set(enabled);
  await saveSetting(CLIPBOARD_FALLBACK_STORAGE_KEY, enabled ? "true" : "false");
}

/** Saves the Clipboard Fallback switch and uses it for the next result. */

/** Restores every Settings option to its default; languages, history, and notes stay. */
export async function resetAllSettings(): Promise<void> {
  activeError.set(null);
  await updateDetectionSpeed("balanced");
  await updateAutoPunctuation(true);
  await updateSmartCleanup(true);
  await updateAutoLanguage(true);
  await updateInputConditioning(true);
  await updateSaveFailedAudio(false);
  await updateQuietAudio(false);
  if (selectedMicrophone() !== "") {
    await updateInputDevice(null);
  }
  await updateClipboardFallback(true);
  if (launchAtStartup()) {
    await toggleLaunchAtStartup(false);
  }
  if (!holdToTalk()) {
    await updateHoldToTalk(true);
  }
  if (hotkey() !== APP_CONFIG.DEFAULT_HOTKEY) {
    await resetHotkey();
  }
}

export async function updateTrayOnly(enabled: boolean): Promise<void> {
  trayOnly.set(enabled);
  await saveSetting(TRAY_ONLY_STORAGE_KEY, enabled ? "true" : "false");
  configureTrayOnlyMode(enabled);
  mainWindowMounted.set(true);
  mainWindowOpen.set(!enabled);
}

export async function completeOnboarding(): Promise<void> {
  onboardingOpen.set(false);
  await saveSetting(ONBOARDING_STORAGE_KEY, "true");
}

export async function toggleLaunchAtStartup(enabled: boolean): Promise<void> {
  activeError.set(null);
  if (await setLaunchAtLogin(enabled)) {
    launchAtStartup.set(enabled);
  } else {
    activeError.set("Launch at startup is not available on this system.");
  }
}

export async function activateLicenseToken(token: string): Promise<string | null> {
  try {
    const next = billing.activateLicenseKey(token);
    entitlement.set(next);
    await refreshModels();
    return null;
  } catch (err) {
    return parseCoreError(err).message;
  }
}

export async function checkForUpdates(): Promise<void> {
  await runUpdateCheck((status) => updateStatus.set(status));
}
