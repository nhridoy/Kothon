/**
 * Typed wrapper around the `voice-core` nshm native module.
 * Enforces the Section 2B Result<T, VoiceCoreError> contract cleanly for TSX screens.
 */

import { VoiceCore } from "voice-core";

export interface VoiceCoreError {
  code: string;
  message: string;
}

export interface Permissions {
  microphone: boolean;
  accessibility: boolean;
}

export interface ModelStatus {
  id: string;
  name: string;
  nativeName: string;
  filename: string;
  sizeBytes: number;
  url: string;
  sha256: string | null;
  downloaded: boolean;
  active: boolean;
  locked: boolean;
}

export interface DictationResult {
  text: string;
  durationMs: number;
  detectedLanguage?: string | null;
  usedLanguage?: string | null;
  transcribeMs?: number;
  cleanupMs?: number;
}

export interface RecoveryInfo {
  durationMs: number;
  savedToDisk: boolean;
}

export interface VocabEntry {
  from: string;
  to: string;
  uses: number;
}

export interface InjectResult {
  method: "unicode" | "clipboard";
}

export interface Entitlement {
  tier: "free" | "pro";
  freeModelId: string | null;
  expiresAt: string | null;
}

export interface DownloadProgress {
  id: string;
  percent: number;
}

export interface StoredTranscript {
  id: number;
  text: string;
  durationMs: number;
  method: string;
  timestamp: string;
}

export interface StoredNote {
  id: number;
  text: string;
  updatedAt: number;
}

export interface ShortcutEvent {
  pressed: boolean;
}

export function parseCoreError(err: unknown): VoiceCoreError {
  const raw = err instanceof Error ? err.message : String(err);
  const idx = raw.indexOf(":");
  if (idx > 0 && /^[A-Z0-9_]+$/.test(raw.slice(0, idx).trim())) {
    return {
      code: raw.slice(0, idx).trim(),
      message: raw.slice(idx + 1).trim(),
    };
  }
  return { code: "CORE_ERROR", message: raw };
}

export const bridge = {
  getPermissions(): Permissions {
    return VoiceCore.getPermissions();
  },

  requestPermissions(): Permissions {
    return VoiceCore.requestPermissions();
  },

  requestMicrophonePermission(): Permissions {
    if (typeof VoiceCore.requestMicrophonePermission !== "function") {
      return this.requestPermissions();
    }
    return VoiceCore.requestMicrophonePermission();
  },

  requestAccessibilityPermission(): Permissions {
    if (typeof VoiceCore.requestAccessibilityPermission !== "function") {
      return this.requestPermissions();
    }
    return VoiceCore.requestAccessibilityPermission();
  },

  async listModels(): Promise<ModelStatus[]> {
    const items = await VoiceCore.listModels();
    return items.map((m) => ({
      ...m,
      sha256: m.sha256 ?? null,
    }));
  },

  onDownloadProgress(cb: (progress: DownloadProgress) => void): () => void {
    return VoiceCore.onDownloadProgress(cb);
  },

  async downloadModel(id: string): Promise<void> {
    return VoiceCore.downloadModel(id);
  },

  async deleteModel(id: string): Promise<void> {
    return VoiceCore.deleteModel(id);
  },

  async setActiveModel(id: string): Promise<void> {
    return VoiceCore.setActiveModel(id);
  },

  startDictation(): void {
    VoiceCore.startDictation();
  },

  async stopDictation(
    finalBeam = 2,
    smartCleanup = true,
    autoPunctuation = true,
    autoLanguage = true,
    conditionAudio = true,
    saveFailedAudio = false
  ): Promise<DictationResult> {
    return VoiceCore.stopDictation(
      finalBeam,
      smartCleanup,
      autoPunctuation,
      autoLanguage,
      conditionAudio,
      saveFailedAudio
    );
  },

  cancelDictation(): void {
    VoiceCore.cancelDictation();
  },

  inputLevel(): number {
    return VoiceCore.inputLevel();
  },

  listInputDevices(): string[] {
    if (typeof VoiceCore.listInputDevices !== "function") return [];
    return VoiceCore.listInputDevices();
  },

  setInputDevice(name: string | null): void {
    if (typeof VoiceCore.setInputDevice !== "function") return;
    VoiceCore.setInputDevice(name);
  },

  setQuietAudio(enabled: boolean): void {
    if (typeof VoiceCore.setQuietAudio !== "function") return;
    VoiceCore.setQuietAudio(enabled);
  },

  setTrayOnlyMode(enabled: boolean): void {
    if (typeof VoiceCore.setTrayOnlyMode !== "function") return;
    VoiceCore.setTrayOnlyMode(enabled);
  },

  async getRecovery(): Promise<RecoveryInfo | null> {
    if (typeof VoiceCore.getRecovery !== "function") return null;
    const info = await VoiceCore.getRecovery();
    return info
      ? { durationMs: info.durationMs, savedToDisk: info.savedToDisk ?? false }
      : null;
  },

  async retryRecovery(
    finalBeam = 2,
    smartCleanup = true,
    autoPunctuation = true,
    autoLanguage = true
  ): Promise<DictationResult> {
    if (typeof VoiceCore.retryRecovery !== "function") {
      return { text: "", durationMs: 0 };
    }
    return VoiceCore.retryRecovery(finalBeam, smartCleanup, autoPunctuation, autoLanguage);
  },

  async discardRecovery(): Promise<void> {
    if (typeof VoiceCore.discardRecovery !== "function") return;
    await VoiceCore.discardRecovery();
  },

  async startShortcutListener(shortcut: string): Promise<boolean> {
    return VoiceCore.startShortcutListener(shortcut);
  },

  async stopShortcutListener(): Promise<void> {
    await VoiceCore.stopShortcutListener();
  },

  takeShortcutEvents(): ShortcutEvent[] {
    return VoiceCore.takeShortcutEvents();
  },

  async previewDictation(windowSeconds = 8, beam = 1): Promise<string> {
    return VoiceCore.previewDictation(windowSeconds, beam);
  },

  async transcribeCurrentDictation(beam = 1): Promise<string> {
    if (typeof VoiceCore.transcribeCurrentDictation !== "function") return "";
    return VoiceCore.transcribeCurrentDictation(beam);
  },

  async listTranscripts(): Promise<StoredTranscript[]> {
    return VoiceCore.listTranscripts();
  },

  async saveTranscript(
    text: string,
    durationMs: number,
    method: string,
    timestamp: string
  ): Promise<StoredTranscript> {
    return VoiceCore.saveTranscript(text, durationMs, method, timestamp);
  },

  async updateTranscript(id: number, text: string): Promise<void> {
    await VoiceCore.updateTranscript(id, text);
  },

  async deleteTranscript(id: number): Promise<void> {
    await VoiceCore.deleteTranscript(id);
  },

  async listVocabulary(): Promise<VocabEntry[]> {
    return VoiceCore.listVocabulary();
  },

  async addVocabulary(from: string, to: string, immediate = true): Promise<VocabEntry[]> {
    return VoiceCore.addVocabulary(from, to, immediate);
  },

  async learnVocabulary(original: string, corrected: string): Promise<VocabEntry[]> {
    return VoiceCore.learnVocabulary(original, corrected);
  },

  async deleteVocabulary(from: string): Promise<VocabEntry[]> {
    return VoiceCore.deleteVocabulary(from);
  },

  async rewriteText(text: string, mode: "polish" | "prompt"): Promise<string> {
    return VoiceCore.rewriteText(text, mode);
  },

  async clearTranscripts(): Promise<void> {
    await VoiceCore.clearTranscripts();
  },

  async listNotes(): Promise<StoredNote[]> {
    return VoiceCore.listNotes();
  },

  async saveNote(text: string, id: number | null): Promise<StoredNote> {
    return VoiceCore.saveNote(text, id);
  },

  async deleteNote(id: number): Promise<void> {
    await VoiceCore.deleteNote(id);
  },

  injectText(text: string, allowClipboardFallback = true): InjectResult {
    const res = VoiceCore.injectText(text, allowClipboardFallback);
    return { method: res.method === "clipboard" ? "clipboard" : "unicode" };
  },

  premiumEnabled(): boolean {
    if (typeof VoiceCore.premiumEnabled !== "function") return true;
    return VoiceCore.premiumEnabled();
  },

  getEntitlement(): Entitlement {
    const res = VoiceCore.getEntitlement();
    return {
      tier: res.tier === "pro" ? "pro" : "free",
      freeModelId: res.freeModelId ?? null,
      expiresAt: res.expiresAt ?? null,
    };
  },

  activateLicense(token: string): Entitlement {
    const res = VoiceCore.activateLicense(token);
    return {
      tier: res.tier === "pro" ? "pro" : "free",
      freeModelId: res.freeModelId ?? null,
      expiresAt: res.expiresAt ?? null,
    };
  },
};
