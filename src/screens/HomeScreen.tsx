import { Clipboard, Scroll, Text, View } from "nsh";
import { StatusPill } from "../components/StatusPill";
import {
  activeError,
  activeModel,
  activeTab,
  autoLanguage,
  autoPunctuation,
  beginHold,
  copyDeliveryPopup,
  cancelEditTranscript,
  cancelDictation,
  clearTranscripts,
  commitEditTranscript,
  deleteTranscript,
  deliveryPopup,
  dictationPhase,
  discardRecovery,
  dismissLanguageSuggestion,
  dismissNotice,
  downloadModelById,
  downloadProgress,
  editingTranscriptId,
  editingTranscriptText,
  endHold,
  formatBytes,
  formatDuration,
  holdToTalk,
  hotkey,
  languageSuggestion,
  lastCopied,
  livePreview,
  models,
  permissions,
  recoveryInfo,
  requestAccessibilityPermission,
  requestMicrophonePermission,
  requestPermissions,
  retryRecovery,
  rewriteTranscriptItem,
  startEditTranscript,
  statusNotice,
  toggleDictation,
  transcriptHistory,
  updateDeliveryPopupText,
  useModelById,
} from "../state/store";
import { Badge } from "../ui/Badge";
import { Button, ButtonLabel } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Input } from "../ui/Input";
import { T } from "../ui/tokens";

function formatHotkeyBadge(shortcut: string): string {
  if (!shortcut) return "No hotkey";
  return shortcut
    .replaceAll("mod", "Cmd/Ctrl")
    .replaceAll("shift", "Shift")
    .replaceAll("alt", "Alt")
    .replaceAll("ctrl", "Ctrl")
    .replaceAll("space", "Space")
    .split("+")
    .map((p) => p.charAt(0).toUpperCase() + p.slice(1))
    .join(" + ");
}

function methodLabel(method: string): string {
  if (method === "unicode") return "Typed";
  if (method === "clipboard") return "Clipboard";
  return "Preview";
}

export function HomeScreen() {
  const missingPermission = () =>
    !permissions().microphone || !permissions().accessibility;
  const latest = () => transcriptHistory()[0];
  const suggestedModel = () => {
    const id = languageSuggestion();
    return id ? models().find((m) => m.id === id) : undefined;
  };
  const suggestionTitle = () => {
    const m = suggestedModel();
    return m ? `Sounds like ${m.nativeName} (${m.name})` : "";
  };
  const suggestionDetail = () => {
    const m = suggestedModel();
    if (!m) return "";
    const activeName = activeModel()?.name ?? "another language";
    if (m.downloaded) {
      return `The ${m.name} pack is installed. Use it to transcribe this language.`;
    }
    if (m.locked) {
      return `Your active language is ${activeName}. Unlock ${m.name} to transcribe it. This phrase was not inserted.`;
    }
    return `Your active language is ${activeName}. Download the ${m.name} pack (${formatBytes(m.sizeBytes)}) to transcribe it. This phrase was not inserted.`;
  };
  const suggestionDownloadLabel = () => {
    const m = suggestedModel();
    if (!m) return "Download";
    const percent = downloadProgress()[m.id];
    return percent !== undefined ? `Downloading… ${percent}%` : `Download ${m.name}`;
  };
  const suggestionUseLabel = () => {
    const m = suggestedModel();
    return m ? `Use ${m.name}` : "Use";
  };
  const suggestionUnlockLabel = () => {
    const m = suggestedModel();
    return m ? `Unlock ${m.name}` : "Unlock";
  };

  const handleCopyLatest = async () => {
    const item = latest();
    if (!item) return;
    try {
      await Clipboard.writeText(item.text);
      lastCopied.set(true);
      setTimeout(() => lastCopied.set(false), 1800);
    } catch (err) {
      activeError.set(err instanceof Error ? err.message : "Clipboard is unavailable.");
    }
  };

  return (
    <Scroll class="flex-1">
      <View class="flex-col gap-4 pb-5">
        {missingPermission() ? (
          <Card tone="warning" class="gap-2.5">
            <View class="flex-row items-start gap-2.5">
              <Icon name="alert" size={16} class={T.textWarning} />
              <View class="flex-1 gap-0.5">
                <Text class={`text-xs font-semibold ${T.textWarning}`}>
                  {!permissions().microphone
                    ? "Microphone access required"
                    : "Accessibility permission needed for typing"}
                </Text>
                <Text class={`text-xs ${T.textMuted}`}>
                  {!permissions().microphone
                    ? "Kothon listens through the microphone to transcribe speech. Audio stays on this device."
                    : "Accessibility lets Kothon type transcribed text into the app you're focused on. If the toggle is already on after an update, remove Kothon from the Accessibility list and add it again."}
                </Text>
              </View>
            </View>
            <Button
              size="sm"
              variant="warning"
              accessibilityLabel="Grant OS permissions"
              onPress={() =>
                void (!permissions().microphone
                  ? requestMicrophonePermission()
                  : requestAccessibilityPermission())
              }
              class="self-start"
            >
              <ButtonLabel>Grant Access</ButtonLabel>
            </Button>
          </Card>
        ) : null}

        {activeError() !== null ? (
          <Card tone="warning" class="py-2.5 px-3.5">
            <Text class={`text-xs ${T.textWarning}`}>{activeError() ?? ""}</Text>
          </Card>
        ) : null}

        {statusNotice() !== null ? (
          <Card tone="soft" class="py-2.5 px-3.5">
            <View class="flex-row items-center justify-between gap-2">
              <Text class={`flex-1 text-xs ${T.textPrimary}`}>{statusNotice() ?? ""}</Text>
              <Button
                size="sm"
                variant="ghost"
                accessibilityLabel="Dismiss notice"
                onPress={dismissNotice}
              >
                <Icon name="x" size={12} class={T.textMuted} />
              </Button>
            </View>
          </Card>
        ) : null}

        {recoveryInfo() ? (
          <Card tone="warning" class="gap-2.5">
            <View class="flex-row items-start gap-2.5">
              <Icon name="alert" size={16} class={T.textWarning} />
              <View class="flex-1 gap-0.5">
                <Text class={`text-sm font-semibold ${T.textWarning}`}>
                  {`Failed recording kept (${formatDuration(recoveryInfo()!.durationMs)})`}
                </Text>
                <Text class={`text-xs leading-5 ${T.textMuted}`}>
                  {recoveryInfo()!.savedToDisk
                    ? "Transcription failed. Retry saves the text and copies it; it does not paste. Audio stays on this computer until you retry or discard."
                    : "Transcription failed. Retry saves the text and copies it; it does not paste. Audio stays in memory for this session only."}
                </Text>
              </View>
            </View>
            <View class="flex-row items-center gap-2">
              <Button
                size="sm"
                variant="primary"
                accessibilityLabel="Retry failed recording"
                onPress={() => void retryRecovery()}
              >
                <ButtonLabel>Retry</ButtonLabel>
              </Button>
              <Button
                size="sm"
                variant="secondary"
                accessibilityLabel="Discard failed recording"
                onPress={() => void discardRecovery()}
              >
                <ButtonLabel>Discard</ButtonLabel>
              </Button>
            </View>
          </Card>
        ) : null}

        {deliveryPopup() !== null ? (
          <Card tone="accent" class="gap-2.5">
            <View class="gap-0.5">
              <Text class={`text-sm font-semibold ${T.textPrimary}`}>
                Typing into the active app failed
              </Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Edit the text, then copy it to paste manually. Changes are saved to history.
              </Text>
            </View>
            <Input
              value={deliveryPopup()!.text}
              onChange={updateDeliveryPopupText}
              accessibilityLabel="Delivery copy text"
            />
            <View class="flex-row items-center gap-2">
              <Button
                size="sm"
                variant="primary"
                accessibilityLabel="Copy delivery text"
                onPress={() => void copyDeliveryPopup()}
              >
                <Icon name="copy" size={12} class="text-white" />
                <ButtonLabel>Copy</ButtonLabel>
              </Button>
              <Button
                size="sm"
                variant="ghost"
                accessibilityLabel="Dismiss delivery popup"
                onPress={() => deliveryPopup.set(null)}
              >
                <ButtonLabel>Dismiss</ButtonLabel>
              </Button>
            </View>
          </Card>
        ) : null}

        {suggestedModel() ? (
          <Card tone="accent" class="gap-2.5">
            <View class="flex-row items-start gap-2.5">
              <Icon name="globe" size={16} class={T.textAccent} />
              <View class="flex-1 gap-0.5">
                <Text class={`text-sm font-semibold ${T.textPrimary}`}>
                  {suggestionTitle()}
                </Text>
                <Text class={`text-xs leading-5 ${T.textMuted}`}>
                  {suggestionDetail()}
                </Text>
              </View>
              <Button
                size="sm"
                variant="ghost"
                accessibilityLabel="Dismiss language suggestion"
                onPress={dismissLanguageSuggestion}
              >
                <Icon name="x" size={13} class={T.textMuted} />
              </Button>
            </View>
            <View class="flex-row items-center gap-2">
              {suggestedModel()!.downloaded ? (
                <Button
                  size="sm"
                  variant="primary"
                  accessibilityLabel={`Use ${suggestedModel()!.name}`}
                  onPress={() => void useModelById(suggestedModel()!.id)}
                >
                  <ButtonLabel>{suggestionUseLabel()}</ButtonLabel>
                </Button>
              ) : suggestedModel()!.locked ? (
                <Button
                  size="sm"
                  variant="warning"
                  accessibilityLabel={`Unlock ${suggestedModel()!.name}`}
                  onPress={() => activeTab.set("upgrade")}
                >
                  <Icon name="lock" size={12} class="text-white" />
                  <ButtonLabel>{suggestionUnlockLabel()}</ButtonLabel>
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="primary"
                  disabled={downloadProgress()[suggestedModel()!.id] !== undefined}
                  accessibilityLabel={`Download ${suggestedModel()!.name}`}
                  onPress={() => void downloadModelById(suggestedModel()!.id)}
                >
                  <Icon name="download" size={12} class="text-white" />
                  <ButtonLabel>{suggestionDownloadLabel()}</ButtonLabel>
                </Button>
              )}
            </View>
          </Card>
        ) : null}

        <Card class="items-center gap-4 py-6">
          <StatusPill
            phase={dictationPhase()}
            permissionNeeded={missingPermission()}
          />

          <View class="flex-row flex-wrap items-center justify-center gap-2">
            <Badge
              label={activeModel() ? `${activeModel()!.name}` : "No model installed"}
              tone={activeModel() ? "accent" : "warning"}
            />
            {autoLanguage() ? <Badge label="Auto language" tone="neutral" /> : null}
            <Badge label={formatHotkeyBadge(hotkey())} tone="neutral" />
          </View>

          <Button
            variant={dictationPhase() === "listening" ? "recording" : "primary"}
            size="lg"
            disabled={dictationPhase() === "transcribing"}
            accessibilityLabel={
              dictationPhase() === "listening"
                ? "Stop dictation"
                : "Start dictation"
            }
            testID="dictation-toggle"
            onPress={holdToTalk() ? undefined : () => void toggleDictation()}
            onPressDown={holdToTalk() ? () => void beginHold() : undefined}
            onPressUp={holdToTalk() ? () => void endHold() : undefined}
            class="w-full"
          >
            <Icon
              name={dictationPhase() === "listening" ? "square" : "mic"}
              size={16}
              class="text-white"
            />
            <ButtonLabel>
              {dictationPhase() === "listening"
                ? "Stop Dictation"
                : dictationPhase() === "transcribing"
                  ? "Transcribing…"
                  : holdToTalk()
                    ? "Hold to Talk"
                    : "Test Mic / Start Dictation"}
            </ButtonLabel>
          </Button>

          {dictationPhase() === "listening" ? (
            <View class="w-full flex-row items-center justify-between gap-2">
              <Text class={`text-xs ${T.textMuted}`}>
                {autoPunctuation()
                  ? "Live preview updates while you speak. Escape cancels."
                  : "Live preview updates while you speak. Escape cancels."}
              </Text>
              <Button
                size="sm"
                variant="ghost"
                accessibilityLabel="Cancel dictation"
                onPress={cancelDictation}
              >
                <Icon name="x" size={13} class={T.textMuted} />
                <ButtonLabel>Cancel</ButtonLabel>
              </Button>
            </View>
          ) : null}

          {dictationPhase() === "listening" ? (
            <View class={`w-full rounded-control ${T.glassSoft} p-3`}>
              <Text class={`text-sm leading-5 select-text ${T.textPrimary}`}>
                {livePreview().trim() || "Listening… speak now"}
              </Text>
            </View>
          ) : null}

          {!activeModel() ? (
            <Button
              size="sm"
              variant="ghost"
              accessibilityLabel="Open Languages tab to download a model"
              onPress={() => activeTab.set("languages")}
            >
              <Icon name="download" size={13} class={T.textAccent} />
              <ButtonLabel class={T.textAccent}>Download a language pack</ButtonLabel>
            </Button>
          ) : null}
        </Card>

        <Card class="gap-3">
          <View class="flex-row items-center justify-between">
            <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
              Transcript History
            </Text>
            <View class="flex-row items-center gap-1.5">
              <Button
                size="sm"
                variant="ghost"
                disabled={!latest()}
                accessibilityLabel="Copy latest transcript"
                onPress={() => void handleCopyLatest()}
              >
                <Icon
                  name={lastCopied() ? "check" : "copy"}
                  size={13}
                  class={lastCopied() ? T.textSuccess : T.textMuted}
                />
                <ButtonLabel class={lastCopied() ? T.textSuccess : T.textMuted}>
                  {lastCopied() ? "Copied" : "Copy"}
                </ButtonLabel>
              </Button>
              <Button
                size="sm"
                variant="ghost"
                disabled={transcriptHistory().length === 0}
                accessibilityLabel="Clear all transcripts"
                onPress={() => void clearTranscripts()}
              >
                <Icon name="trash" size={13} class={T.textMuted} />
                <ButtonLabel>Clear</ButtonLabel>
              </Button>
            </View>
          </View>

          {transcriptHistory().length === 0 ? (
            <View class="items-center py-6 gap-1">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>
                Ready to dictate
              </Text>
              <Text class={`text-xs text-center ${T.textMuted}`}>
                Press Start Dictation or use your global hotkey. Audio stays in memory and never leaves your device.
              </Text>
              <Text class={`text-[11px] text-center ${T.textMuted}`}>
                Voice commands: “polish that”, “prompt that”, “correct word to word”.
              </Text>
            </View>
          ) : (
            <View class="flex-col gap-2">
              <Each of={transcriptHistory()} key={(item) => String(item.id)}>
                {(item) => (
                  <View class={`rounded-control ${T.glassSoft} p-3 gap-1.5`}>
                    {editingTranscriptId() === item().id ? (
                      <View class="gap-2">
                        <Input
                          value={editingTranscriptText()}
                          onChange={(value) => editingTranscriptText.set(value)}
                          accessibilityLabel="Edit transcript"
                        />
                        <View class="flex-row items-center gap-1.5">
                          <Button
                            size="sm"
                            variant="primary"
                            accessibilityLabel="Save transcript"
                            onPress={() => void commitEditTranscript()}
                          >
                            <Icon name="check" size={13} class="text-white" />
                            <ButtonLabel>Save</ButtonLabel>
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            accessibilityLabel="Cancel editing transcript"
                            onPress={cancelEditTranscript}
                          >
                            <ButtonLabel>Cancel</ButtonLabel>
                          </Button>
                        </View>
                      </View>
                    ) : (
                      <Text class={`text-sm leading-5 select-text ${T.textPrimary}`}>
                        {item().text}
                      </Text>
                    )}
                    <View class="flex-row items-center justify-between gap-2">
                      <View class="flex-row items-center gap-2">
                        <Text class={`text-[11px] ${T.textMuted} ${T.tabular}`}>
                          {item().timestamp} · {formatDuration(item().durationMs)}
                        </Text>
                        <Badge label={methodLabel(item().method)} tone="neutral" />
                      </View>
                      <View class="flex-row items-center gap-0.5">
                        <Button
                          size="sm"
                          variant="ghost"
                          accessibilityLabel={`Polish transcript ${item().id}`}
                          onPress={() => void rewriteTranscriptItem(item(), "polish")}
                        >
                          <Icon name="sparkles" size={13} class={T.textMuted} />
                          <ButtonLabel>Polish</ButtonLabel>
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          accessibilityLabel={`Prompt transcript ${item().id}`}
                          onPress={() => void rewriteTranscriptItem(item(), "prompt")}
                        >
                          <ButtonLabel>Prompt</ButtonLabel>
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          accessibilityLabel="Edit transcript"
                          onPress={() => startEditTranscript(item())}
                        >
                          <Icon name="pencil" size={13} class={T.textMuted} />
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          accessibilityLabel="Delete transcript"
                          onPress={() => void deleteTranscript(item().id)}
                        >
                          <Icon name="trash" size={13} class={T.textMuted} />
                        </Button>
                      </View>
                    </View>
                  </View>
                )}
              </Each>
            </View>
          )}
        </Card>
      </View>
    </Scroll>
  );
}
