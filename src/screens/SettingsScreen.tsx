import { Scroll, Text, View } from "nsh";
import { ShortcutInput, Tab, Tabs } from "nsh/base";
import { APP_CONFIG } from "../config/app";
import {
  activeError,
  addVocabularyPhrase,
  autoLanguage,
  autoPunctuation,
  checkForUpdates,
  clipboardFallback,
  deleteVocabularyPhrase,
  detectionSpeed,
  diagnostics,
  type DetectionSpeed,
  holdToTalk,
  hotkey,
  inputConditioning,
  inputDevices,
  installedVersions,
  launchAtStartup,
  quietAudio,
  refreshInputDevices,
  saveFailedAudio,
  selectedMicrophone,
  resetAllSettings,
  resetHotkey,
  smartCleanup,
  toggleLaunchAtStartup,
  trayOnly,
  updateAutoLanguage,
  updateAutoPunctuation,
  updateClipboardFallback,
  updateDetectionSpeed,
  updateHoldToTalk,
  updateHotkey,
  updateInputConditioning,
  updateInputDevice,
  updateQuietAudio,
  updateSaveFailedAudio,
  updateSmartCleanup,
  updateStatus,
  updateTrayOnly,
  vocabDraftFrom,
  vocabDraftTo,
  vocabulary,
} from "../state/store";
import { Badge } from "../ui/Badge";
import { Button, ButtonLabel } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Input } from "../ui/Input";
import { ProgressBar } from "../ui/ProgressBar";
import { Separator } from "../ui/Separator";
import { Switch } from "../ui/Switch";
import { glassInteractive, T } from "../ui/tokens";

function formatShortcut(shortcut: string): string {
  if (!shortcut.trim()) return "None";
  return shortcut
    .split("+")
    .map((part) => {
      const key = part.toLowerCase();
      if (key === "mod") return "Cmd/Ctrl";
      if (key === "cmd" || key === "command" || key === "meta" || key === "super" || key === "win") {
        return "Cmd/Win";
      }
      if (key === "ctrl" || key === "control") return "Ctrl";
      if (key === "alt" || key === "option" || key === "opt") return "Alt";
      if (key === "shift") return "Shift";
      if (key === "space") return "Space";
      return part.charAt(0).toUpperCase() + part.slice(1);
    })
    .join(" + ");
}

const DETECTION_OPTIONS: ReadonlyArray<{
  id: DetectionSpeed;
  label: string;
  detail: string;
}> = [
  {
    id: "fast",
    label: "Fast",
    detail: "Preview every 0.4 s, final quality 1/4. Fastest, less accurate.",
  },
  {
    id: "balanced",
    label: "Balanced",
    detail: "Preview every 0.6 s, final quality 2/4. Good speed and accuracy (default).",
  },
  {
    id: "accurate",
    label: "Accurate",
    detail: "Preview every 1 s, final quality 4/4. Slowest, most accurate.",
  },
];

function detectionDetail(speed: DetectionSpeed): string {
  return DETECTION_OPTIONS.find((item) => item.id === speed)?.detail ?? "";
}

export function SettingsScreen() {
  const atDefaults = () =>
    hotkey() === APP_CONFIG.DEFAULT_HOTKEY &&
    holdToTalk() &&
    detectionSpeed() === "balanced" &&
    !launchAtStartup() &&
    autoPunctuation() &&
    smartCleanup() &&
    autoLanguage() &&
    inputConditioning() &&
    !saveFailedAudio() &&
    !quietAudio() &&
    selectedMicrophone() === "" &&
    clipboardFallback();

  return (
    <Scroll class="flex-1">
      <View class="flex-col gap-4 pb-5">
        {activeError() !== null ? (
          <Card tone="warning" class="py-2.5 px-3.5">
            <Text class={`text-xs ${T.textWarning}`}>{activeError() ?? ""}</Text>
          </Card>
        ) : null}

        <Card class="gap-3">
          <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
            Dictation
          </Text>

          <View class="gap-2">
            <View class="gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Detection Speed</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Changes how fast text appears and how strong the final check is. Faster settings use less accurate decoding.
              </Text>
            </View>
            <Tabs
              orientation="horizontal"
              accessibilityLabel="Detection speed"
              class="flex-row w-full gap-1 rounded-full bg-black/5 dark:bg-white/8 p-1 corner-round"
              indicatorClass="inset-y-1 rounded-full glass backdrop-blur-xl corner-round"
              indicatorStyle={glassInteractive()}
            >
              <Each of={DETECTION_OPTIONS} key={(item) => item.id}>
                {(item) => (
                  <Tab
                    selected={detectionSpeed() === item().id}
                    accessibilityLabel={`Detection speed: ${item().label}`}
                    onPress={() => void updateDetectionSpeed(item().id)}
                    class={`group flex-1 items-center justify-center rounded-full py-1.5 ${T.motionInstant} ${T.focusRing}`}
                  >
                    <Text class="text-xs font-medium text-subtle-light dark:text-subtle-dark group-selected:text-ink-light dark:group-selected:text-ink-dark">
                      {item().label}
                    </Text>
                  </Tab>
                )}
              </Each>
            </Tabs>
            <Text class={`text-xs leading-5 ${T.textMuted}`}>
              {detectionDetail(detectionSpeed())}
            </Text>
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Global Hotkey</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Keys that start and stop dictation from any app. The new shortcut is saved and replaces the default {formatShortcut(APP_CONFIG.DEFAULT_HOTKEY)}.
              </Text>
            </View>
            <View class="flex-row items-center gap-1.5">
              <ShortcutInput
                value={hotkey()}
                onChange={({ value }) => void updateHotkey(value)}
                placeholder="Record shortcut"
                accessibilityLabel="Global dictation hotkey"
                class={`h-8 min-w-28 justify-center rounded-control ${T.glassField} px-2.5 text-xs font-medium ${T.textPrimary} ${T.motionInstant} ${T.focusRing}`}
              />
              <Button
                size="sm"
                variant="ghost"
                disabled={hotkey() === APP_CONFIG.DEFAULT_HOTKEY}
                accessibilityLabel="Reset shortcut to default"
                onPress={() => void resetHotkey()}
              >
                <ButtonLabel>Reset</ButtonLabel>
              </Button>
            </View>
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Hold to Talk</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: hold the shortcut or button while you speak, then release to finish. Off: press once to start and press again to stop.
              </Text>
            </View>
            <Switch
              checked={holdToTalk()}
              onChange={(v) => void updateHoldToTalk(v)}
              accessibilityLabel="Hold to talk"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Auto Language</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: detect the spoken language and use an installed pack. Pause briefly when you switch language. Off: always use the active pack.
              </Text>
            </View>
            <Switch
              checked={autoLanguage()}
              onChange={(v) => void updateAutoLanguage(v)}
              accessibilityLabel="Auto language detection"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Launch at Startup</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: Kothon opens in the menu bar or tray when you sign in, so the shortcut is always ready.
              </Text>
            </View>
            <Switch
              checked={launchAtStartup()}
              onChange={(checked) => void toggleLaunchAtStartup(checked)}
              accessibilityLabel="Launch at startup"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Tray-Only Mode</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: hide the main window and keep Kothon in the menu bar or tray. Use the tray icon or panel to open it. Off: show the main window normally.
              </Text>
            </View>
            <Switch
              checked={trayOnly()}
              onChange={(v) => void updateTrayOnly(v)}
              accessibilityLabel="Tray-only mode"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Smart Cleanup</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: remove filler words, fix self-corrections, spoken lists, small grammar errors, and apply learned vocabulary. Off: keep the raw words.
              </Text>
            </View>
            <Switch
              checked={smartCleanup()}
              onChange={(v) => void updateSmartCleanup(v)}
              accessibilityLabel="Smart cleanup"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Noise Suppression & Auto Gain</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: remove DC offset, lower very quiet room noise, and raise quiet speech before transcription. Off: use raw microphone audio.
              </Text>
            </View>
            <Switch
              checked={inputConditioning()}
              onChange={(v) => void updateInputConditioning(v)}
              accessibilityLabel="Noise suppression and auto gain"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Quiet Audio (macOS)</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: lower other app audio while recording and restore it when you stop. Off: keep other audio unchanged. No effect on other systems.
              </Text>
            </View>
            <Switch
              checked={quietAudio()}
              onChange={(v) => void updateQuietAudio(v)}
              accessibilityLabel="Quiet audio while dictating"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Save Failed Recordings</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: if transcription fails, save the audio as a local file so Retry works after a restart. Off: keep failed audio in memory only. Audio is never uploaded.
              </Text>
            </View>
            <Switch
              checked={saveFailedAudio()}
              onChange={(v) => void updateSaveFailedAudio(v)}
              accessibilityLabel="Save failed recordings"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Auto Punctuation</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: capitalize sentence starts and add closing punctuation. Off: insert text without added punctuation.
              </Text>
            </View>
            <Switch
              checked={autoPunctuation()}
              onChange={(v) => void updateAutoPunctuation(v)}
              accessibilityLabel="Auto punctuation and capitalization"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Paste via Clipboard</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: paste text into the active app through the clipboard and restore your clipboard afterwards. Off: type with synthetic key events, which some apps ignore.
              </Text>
            </View>
            <Switch
              checked={clipboardFallback()}
              onChange={(v) => void updateClipboardFallback(v)}
              accessibilityLabel="Allow clipboard paste fallback"
            />
          </View>

          <Separator />

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Reset to Defaults</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Restores the default shortcut, Detection Speed, and all switches above. Languages, history, saved notes, and vocabulary stay.
              </Text>
            </View>
            <Button
              size="sm"
              variant="secondary"
              disabled={atDefaults()}
              accessibilityLabel="Reset all settings to defaults"
              testID="reset-settings-btn"
              onPress={() => void resetAllSettings()}
            >
              <Icon name="refresh" size={13} class={T.textPrimary} />
              <ButtonLabel>Reset to Defaults</ButtonLabel>
            </Button>
          </View>
        </Card>

        <Card class="gap-3">
          <View class="flex-row items-center justify-between">
            <View class="flex-1 gap-0.5">
              <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
                Microphone
              </Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Pick the input device for dictation. If a saved device is unplugged, Kothon falls back to the system default.
              </Text>
            </View>
            <Button
              size="sm"
              variant="ghost"
              accessibilityLabel="Refresh microphone list"
              onPress={refreshInputDevices}
            >
              <Icon name="refresh" size={13} class={T.textMuted} />
            </Button>
          </View>
          <View class={`flex-row items-center justify-between gap-2 rounded-control ${T.glassSoft} px-3 py-2`}>
            <Text class={`flex-1 text-sm ${T.textPrimary}`}>System Default</Text>
            {selectedMicrophone() === "" ? (
              <Badge label="Selected" tone="success" />
            ) : (
              <Button
                size="sm"
                variant="secondary"
                accessibilityLabel="Use system default microphone"
                onPress={() => void updateInputDevice(null)}
              >
                <ButtonLabel>Use</ButtonLabel>
              </Button>
            )}
          </View>
          {inputDevices().length === 0 ? (
            <Text class={`text-xs ${T.textMuted}`}>No extra input devices found.</Text>
          ) : (
            <View class="flex-col gap-1.5">
              <Each of={inputDevices()} key={(name) => name}>
                {(name) => (
                  <View class={`flex-row items-center justify-between gap-2 rounded-control ${T.glassSoft} px-3 py-2`}>
                    <Text class={`flex-1 text-sm truncate ${T.textPrimary}`}>{name()}</Text>
                    {selectedMicrophone() === name() ? (
                      <Badge label="Selected" tone="success" />
                    ) : (
                      <Button
                        size="sm"
                        variant="secondary"
                        accessibilityLabel={`Use microphone ${name()}`}
                        onPress={() => void updateInputDevice(name())}
                      >
                        <ButtonLabel>Use</ButtonLabel>
                      </Button>
                    )}
                  </View>
                )}
              </Each>
            </View>
          )}
        </Card>

        <Card class="gap-3">
          <View class="gap-0.5">
            <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
              Vocabulary
            </Text>
            <Text class={`text-xs leading-5 ${T.textMuted}`}>
              Correct a word in a saved transcript twice, say “correct word to word”, or add a pair here. Applied pairs also guide recognition.
            </Text>
          </View>
          {vocabulary().length === 0 ? (
            <Text class={`text-xs ${T.textMuted}`}>
              No words yet. Add a heard word and its correct spelling below.
            </Text>
          ) : (
            <View class="flex-col gap-1.5">
              <Each of={vocabulary()} key={(entry) => entry.from}>
                {(entry) => (
                  <View class={`flex-row items-center justify-between gap-2 rounded-control ${T.glassSoft} px-3 py-2`}>
                    <View class="flex-1 gap-0.5">
                      <Text class={`text-sm ${T.textPrimary}`}>{`${entry().from} → ${entry().to}`}</Text>
                      <Text class={`text-[11px] ${T.textMuted}`}>
                        {entry().uses >= 2 ? "Applied automatically" : "1 of 2 uses"}
                      </Text>
                    </View>
                    <Button
                      size="sm"
                      variant="ghost"
                      accessibilityLabel={`Delete word ${entry().from}`}
                      onPress={() => void deleteVocabularyPhrase(entry().from)}
                    >
                      <Icon name="trash" size={13} class={T.textMuted} />
                    </Button>
                  </View>
                )}
              </Each>
            </View>
          )}
          <View class="flex-row items-center gap-2">
            <Input
              value={vocabDraftFrom()}
              onChange={(value) => vocabDraftFrom.set(value)}
              placeholder="Heard word or phrase"
              accessibilityLabel="Heard word or phrase"
              class="flex-1"
            />
            <Input
              value={vocabDraftTo()}
              onChange={(value) => vocabDraftTo.set(value)}
              placeholder="Correct spelling"
              accessibilityLabel="Correct spelling"
              class="flex-1"
            />
          </View>
          <Button
            size="sm"
            variant="primary"
            class="self-start"
            disabled={!vocabDraftFrom().trim() || !vocabDraftTo().trim()}
            accessibilityLabel="Add vocabulary word"
            onPress={() => void addVocabularyPhrase(vocabDraftFrom(), vocabDraftTo())}
          >
            <Icon name="plus" size={13} class="text-white" />
            <ButtonLabel>Add Word</ButtonLabel>
          </Button>
        </Card>

        <Card class="gap-3">
          <View class="gap-0.5">
            <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
              Diagnostics
            </Text>
            <Text class={`text-xs leading-5 ${T.textMuted}`}>
              Last 10 dictation attempts, kept in memory only. No audio or text is stored here.
            </Text>
          </View>
          {diagnostics().length === 0 ? (
            <Text class={`text-xs ${T.textMuted}`}>No diagnostics yet.</Text>
          ) : (
            <View class="flex-col gap-1.5">
              <Each of={diagnostics()} key={(entry) => `${entry.time}-${entry.totalMs}-${entry.ok}-${entry.audioMs}`}>
                {(entry) => (
                  <View class={`flex-col gap-0.5 rounded-control ${T.glassSoft} px-3 py-2`}>
                    <Text class={`text-xs font-medium ${entry().ok ? T.textPrimary : T.textWarning}`}>
                      {`${entry().time} · ${entry().ok ? "OK" : "Failed"} · ${entry().totalMs} ms total`}
                    </Text>
                    <Text class={`text-[11px] ${T.textMuted} ${T.tabular}`}>
                      {`Audio ${(entry().audioMs / 1000).toFixed(1)} s · Transcribe ${entry().transcribeMs} ms · Cleanup ${entry().cleanupMs} ms · Delivery ${entry().deliveryMs} ms`}
                    </Text>
                  </View>
                )}
              </Each>
            </View>
          )}
        </Card>

        <Card class="gap-3">
          <View class="flex-row items-center justify-between">
            <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
              Updates
            </Text>
            <Badge
              label={
                installedVersions().packageBuild !== null
                  ? `v${installedVersions().appVersion} · OTA #${installedVersions().packageBuild}`
                  : `v${installedVersions().appVersion}`
              }
              tone="neutral"
              tabular
            />
          </View>

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Software Update</Text>
              <Text class={`text-xs ${T.textMuted}`}>
                Signed Ed25519 .nshpkg & desktop releases
              </Text>
            </View>
            <Button
              size="sm"
              variant="secondary"
              disabled={updateStatus().kind === "checking" || updateStatus().kind === "downloading"}
              accessibilityLabel="Check for updates"
              testID="check-updates-btn"
              onPress={() => void checkForUpdates()}
            >
              <Icon name="refresh" size={13} class={T.textPrimary} />
              <ButtonLabel>
                {updateStatus().kind === "checking" ? "Checking…" : "Check for Updates"}
              </ButtonLabel>
            </Button>
          </View>

          {updateStatus().kind !== "idle" ? (
            <View class="gap-1.5">
              <Text
                class={`text-xs ${
                  updateStatus().kind === "error"
                    ? T.textWarning
                    : updateStatus().kind === "up-to-date" || updateStatus().kind === "ready"
                      ? T.textSuccess
                      : T.textMuted
                }`}
              >
                {updateStatus().label}
              </Text>
              {updateStatus().kind === "downloading" ? (
                <ProgressBar percent={updateStatus().progress ?? 0} />
              ) : null}
            </View>
          ) : null}
        </Card>

        <Card class="gap-2.5">
          <View class="flex-row items-center gap-2">
            <Icon name="shield" size={15} class={T.textSuccess} />
            <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
              Privacy & Notices
            </Text>
          </View>
          <Text class={`text-sm font-medium ${T.textPrimary}`}>
            100% offline. Audio never leaves your device.
          </Text>
          <Text class={`text-xs leading-5 ${T.textMuted}`}>
            {`Audio stays in zeroizing memory and is never logged. Failed recordings stay in memory only unless Save Failed Recordings is on, which keeps a local recovery file until you retry or discard it. Transcribed text is never logged. Powered by ${APP_CONFIG.APP_NAME}, NSH, TinyASR (Apache-2.0), and Silero VAD (MIT). See THIRD_PARTY_NOTICES.md in the repository for full attributions.`}
          </Text>
        </Card>
      </View>
    </Scroll>
  );
}
