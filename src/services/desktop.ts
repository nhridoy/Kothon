/**
 * Desktop lifecycle service using `nsh/desktop`:
 * - Tray / menu bar icon with single non-looping menu update (avoids Windows Tray.set-while-open quirk)
 * - Configurable global hotkey registration (toggle) or native key-down/key-up hold detection
 * - Launch-at-login toggle
 * - Background persistence when the window closes
 */

import { platform } from "nsh";
import {
  Application,
  GlobalShortcut,
  isAvailable,
  Tray,
  Window,
  type TrayOptions,
} from "nsh/desktop";
import trayIcon from "../../assets/tray-icon.svg";
import { APP_CONFIG } from "../config/app";
import { bridge } from "./bridge";

export interface DesktopCallbacks {
  onToggleDictation: () => void;
  onOpenSettings: () => void;
  onCheckUpdates: () => void;
  onCopyLastTranscript: () => void;
  onFixAccessibility: () => void;
  onShowPanel: () => void;
}

export interface ShortcutHandlers {
  onPress: () => void;
  onRelease: () => void;
}

let activeShortcut: string | null = null;

function isSingleModifierShortcut(shortcut: string): boolean {
  return /^(ctrl|control|alt|option|opt|shift|meta|cmd|command|super|win)$/i.test(
    shortcut.trim()
  );
}
let holdShortcut: string | null = null;
let holdPollTimer: ReturnType<typeof setInterval> | null = null;
let lastTraySignature: string | null = null;
let lastTrayCallbacks: DesktopCallbacks | null = null;
let lastTrayWaveformKey: string | null = null;
let lastTrayWaveformAt = 0;
let trayWaveformPhase = 0;
const trayWaveformFrames = new Map<string, string>();

/** How often the native shortcut event queue is drained in hold-to-talk mode. */
const HOLD_POLL_INTERVAL_MS = 16;
/** How often the menu-bar/tray waveform frame can change while listening. */
const TRAY_WAVEFORM_INTERVAL_MS = 90;
/** Repeated Tray.set calls can dismiss an open Windows tray menu. */
const ANIMATE_TRAY_ICON = platform.os !== "windows";

function trayFrameUri(levelBucket: number, phase: number): string {
  const amplitude = [0.26, 0.5, 0.76, 1][levelBucket] ?? 0.26;
  const heights = [0, 1, 2, 3, 4].map((i) => {
    const distance = Math.abs(i - 2) / 2;
    const shape = 1 - 0.28 * distance;
    const wave = 0.5 + 0.5 * Math.abs(Math.sin(phase * 0.95 + i * 1.05));
    const value = 0.18 + amplitude * 0.82 * shape * wave;
    return Math.max(0.16, Math.min(1, value));
  });
  const bars = heights
    .map((value, i) => {
      const height = (3 + value * 16).toFixed(1);
      const y = (12 - (3 + value * 16) / 2).toFixed(1);
      const x = (0.5 + i * 5).toFixed(1);
      return `<rect x="${x}" y="${y}" width="3" height="${height}" rx="1.5" fill="#2563EB"/>`;
    })
    .join("");
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">${bars}</svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

function trayOptions(
  isListening: boolean,
  icon: TrayOptions["icon"],
  callbacks: DesktopCallbacks
): TrayOptions {
  return {
    icon,
    tooltip: isListening
      ? `${APP_CONFIG.APP_NAME} — Listening…`
      : `${APP_CONFIG.APP_NAME} — Offline Voice Writing`,
    menu: [
      {
        label: isListening ? "Stop Dictation" : "Start Dictation",
        onSelect: () => callbacks.onToggleDictation(),
      },
      {
        label: "Copy Last Transcript",
        onSelect: () => callbacks.onCopyLastTranscript(),
      },
      { type: "separator" },
      {
        label: "Fix Accessibility Permission",
        onSelect: () => callbacks.onFixAccessibility(),
      },
      {
        label: "Open Settings",
        onSelect: () => {
          Window.get("main")?.focus();
          callbacks.onOpenSettings();
        },
      },
      {
        label: "Check for Updates",
        onSelect: () => {
          Window.get("main")?.focus();
          callbacks.onCheckUpdates();
        },
      },
      { type: "separator" },
      {
        label: `Quit ${APP_CONFIG.APP_NAME}`,
        role: "quit",
      },
    ],
  };
}

export function syncTrayMenu(
  isListening: boolean,
  callbacks: DesktopCallbacks
): void {
  if (!isAvailable) return;

  lastTrayCallbacks = callbacks;
  const signature = isListening ? "listening" : "idle";
  // Guard against repeated Tray.set(...) calls that dismiss an open Windows menu.
  if (lastTraySignature === signature) return;
  lastTraySignature = signature;
  lastTrayWaveformKey = null;
  lastTrayWaveformAt = 0;
  Tray.set(trayOptions(isListening, trayIcon, callbacks));
}

/** Moves the menu-bar/tray icon like the in-app waveform while listening. */
export function updateTrayWaveform(level: number): void {
  if (!isAvailable || !ANIMATE_TRAY_ICON || lastTraySignature !== "listening") return;
  const callbacks = lastTrayCallbacks;
  if (!callbacks) return;
  const now = Date.now();
  if (now - lastTrayWaveformAt < TRAY_WAVEFORM_INTERVAL_MS) return;
  lastTrayWaveformAt = now;
  const clamped = Math.max(0, Math.min(1, level));
  const bucket = clamped < 0.22 ? 0 : clamped < 0.45 ? 1 : clamped < 0.7 ? 2 : 3;
  trayWaveformPhase = (trayWaveformPhase + 1) % 6;
  const key = `${bucket}:${trayWaveformPhase}`;
  if (key === lastTrayWaveformKey) return;
  lastTrayWaveformKey = key;
  let icon = trayWaveformFrames.get(key);
  if (!icon) {
    icon = trayFrameUri(bucket, trayWaveformPhase);
    trayWaveformFrames.set(key, icon);
  }
  Tray.set(trayOptions(true, icon, callbacks));
}

function unregisterNshShortcut(): void {
  if (activeShortcut) {
    GlobalShortcut.unregister(activeShortcut);
    activeShortcut = null;
  }
}

async function stopHoldShortcut(): Promise<void> {
  if (holdPollTimer !== null) {
    clearInterval(holdPollTimer);
    holdPollTimer = null;
  }
  if (holdShortcut) {
    holdShortcut = null;
    try {
      await bridge.stopShortcutListener();
    } catch {
      // The shortcut is gone even if the listener was already stopped.
    }
  }
}

/**
 * Registers the global dictation shortcut.
 *
 * With `holdToTalk` false, presses toggle dictation through `nsh/desktop`'s
 * `GlobalShortcut`. With `holdToTalk` true, native key-down/key-up detection is
 * used so pressing starts recording and releasing stops it.
 */
export async function registerDictationShortcut(
  shortcut: string,
  handlers: ShortcutHandlers,
  holdToTalk: boolean
): Promise<boolean> {
  if (!isAvailable) return false;

  const normalized = shortcut.trim();
  if (!normalized) {
    unregisterNshShortcut();
    await stopHoldShortcut();
    return true;
  }

  const useNativeListener = holdToTalk || isSingleModifierShortcut(normalized);
  if (useNativeListener) {
    if (holdShortcut === normalized) return true;
    unregisterNshShortcut();
    await stopHoldShortcut();
    let ok = false;
    try {
      ok = await bridge.startShortcutListener(normalized);
    } catch {
      ok = false;
    }
    if (!ok) return false;
    holdShortcut = normalized;
    holdPollTimer = setInterval(() => {
      let events;
      try {
        events = bridge.takeShortcutEvents();
      } catch {
        return;
      }
      for (const event of events) {
        if (event.pressed) {
          handlers.onPress();
        } else if (holdToTalk) {
          handlers.onRelease();
        }
      }
    }, HOLD_POLL_INTERVAL_MS);
    return true;
  }

  await stopHoldShortcut();
  if (activeShortcut === normalized) return true;

  const ok = await GlobalShortcut.register(normalized, handlers.onPress);
  if (ok) {
    unregisterNshShortcut();
    activeShortcut = normalized;
  }
  return ok;
}

export function clearDesktopShortcuts(): void {
  if (!isAvailable) return;
  void stopHoldShortcut();
  GlobalShortcut.unregisterAll();
  activeShortcut = null;
}

export async function getLaunchAtLogin(): Promise<boolean> {
  if (!isAvailable) return false;
  try {
    return await Application.launchAtLogin();
  } catch {
    return false;
  }
}

export async function setLaunchAtLogin(enabled: boolean): Promise<boolean> {
  if (!isAvailable) return false;
  try {
    await Application.setLaunchAtLogin(enabled);
    return true;
  } catch {
    // Unsupported on development runs or some Linux desktops.
    return false;
  }
}

export function configureTrayOnlyMode(enabled: boolean): void {
  if (!isAvailable) return;
  try {
    bridge.setTrayOnlyMode(enabled);
  } catch {
    // Activation policy is macOS-only; ignore elsewhere.
  }
}

export function configureBackgroundQuitMode(): void {
  if (!isAvailable) return;
  try {
    // Keep app running in the menu bar / system tray after window closes.
    Application.setQuitMode("explicit");
  } catch {
    // Fallback if runtime version uses a different quit mode API.
  }
}
