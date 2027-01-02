import { Scroll, Text, View } from "nsh";
import { ShortcutInput, Tab, Tabs } from "nsh/base";
import { titleBar } from "nsh/desktop";
import { APP_CONFIG } from "../config/app";
import {
  autoLanguage,
  completeOnboarding,
  detectionSpeed,
  holdToTalk,
  hotkey,
  resetHotkey,
  trayOnly,
  updateAutoLanguage,
  updateDetectionSpeed,
  updateHoldToTalk,
  updateHotkey,
  updateTrayOnly,
  type DetectionSpeed,
} from "../state/store";
import { Button, ButtonLabel } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Switch } from "../ui/Switch";
import { T } from "../ui/tokens";

const DETECTION_OPTIONS: ReadonlyArray<{ id: DetectionSpeed; label: string }> = [
  { id: "fast", label: "Fast" },
  { id: "balanced", label: "Balanced" },
  { id: "accurate", label: "Accurate" },
];

export function OnboardingScreen() {
  const tb = titleBar();
  return (
    <View class="flex-1 flex-col">
      <View
        desktop={{ windowDrag: true }}
        class="flex-row items-center"
        style={{
          height: tb.height || 44,
          paddingLeft: Math.max((tb.left || 78) + 12, 90),
          paddingRight: 12,
        }}
      >
        <Text class={`text-sm font-semibold tracking-tight ${T.textPrimary}`}>
          {APP_CONFIG.APP_NAME}
        </Text>
      </View>
      <Scroll class="flex-1">
        <View class="flex-col gap-4 px-5 pb-5">
        <View class="gap-1">
          <Text class={`text-2xl font-semibold ${T.textPrimary}`}>
            Welcome to Kothon
          </Text>
          <Text class={`text-sm ${T.textMuted}`}>
            Choose how dictation works. You can change these later in Settings.
          </Text>
        </View>

        <Card class="gap-3">
          <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
            Dictation
          </Text>

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Hold to Talk</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                On: hold the shortcut while you speak, then release to finish. Off: press once to start and again to stop.
              </Text>
            </View>
            <Switch
              checked={holdToTalk()}
              onChange={(v) => void updateHoldToTalk(v)}
              accessibilityLabel="Hold to talk"
            />
          </View>

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Global Hotkey</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Keys that start and stop dictation from any app.
              </Text>
            </View>
            <View class="flex-row items-center gap-1.5">
              <ShortcutInput
                value={hotkey()}
                onChange={({ value }) => void updateHotkey(value)}
                placeholder="Record shortcut"
                accessibilityLabel="Global dictation hotkey"
                class={`h-8 min-w-28 justify-center rounded-control ${T.glassField} px-2.5 text-xs font-medium ${T.textPrimary}`}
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

          <View class="gap-2">
            <Text class={`text-sm font-medium ${T.textPrimary}`}>Detection Speed</Text>
            <Tabs
              orientation="horizontal"
              accessibilityLabel="Detection speed"
              class="flex-row w-full gap-1 rounded-full bg-black/5 dark:bg-white/8 p-1 corner-round"
              indicatorClass="inset-y-1 rounded-full glass backdrop-blur-xl corner-round"
              indicatorStyle={{ glassEffect: "regular interactive", backdropFilter: "blur(20px)" }}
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
          </View>

          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Auto Language</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Detect the spoken language and use an installed pack.
              </Text>
            </View>
            <Switch
              checked={autoLanguage()}
              onChange={(v) => void updateAutoLanguage(v)}
              accessibilityLabel="Auto language detection"
            />
          </View>
        </Card>

        <Card class="gap-3">
          <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
            App
          </Text>
          <View class="flex-row items-center justify-between gap-3">
            <View class="flex-1 gap-0.5">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>Tray-Only Mode</Text>
              <Text class={`text-xs leading-5 ${T.textMuted}`}>
                Keep Kothon in the menu bar or tray. Open it from the tray icon.
              </Text>
            </View>
            <Switch
              checked={trayOnly()}
              onChange={(v) => void updateTrayOnly(v)}
              accessibilityLabel="Tray-only mode"
            />
          </View>
        </Card>

        <Button
          variant="primary"
          size="lg"
          class="w-full"
          accessibilityLabel="Finish onboarding"
          onPress={() => void completeOnboarding()}
        >
          <Icon name="check" size={16} class="text-white" style={{ tintColor: "white" }} />
          <ButtonLabel>Get Started</ButtonLabel>
        </Button>
        </View>
      </Scroll>
    </View>
  );
}
