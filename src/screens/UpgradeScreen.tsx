import { platform, Scroll, signal, Text, View } from "nsh";
import { APP_CONFIG } from "../config/app";
import { billing } from "../services/billing";
import { activateLicenseToken, entitlement, models } from "../state/store";
import { Badge } from "../ui/Badge";
import { Button, ButtonLabel } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Input } from "../ui/Input";
import { Separator } from "../ui/Separator";
import { T } from "../ui/tokens";

export function UpgradeScreen() {
  const keyInput = signal("");
  const busy = signal(false);
  const feedback = signal<{ tone: "error" | "success"; text: string } | null>(null);

  const isPro = () => entitlement().tier === "pro";

  const handleActivate = async () => {
    const token = keyInput().trim();
    if (!token) {
      feedback.set({ tone: "error", text: "Paste your Ed25519 license key first." });
      return;
    }
    busy.set(true);
    feedback.set(null);
    const err = await activateLicenseToken(token);
    busy.set(false);
    if (err) {
      feedback.set({ tone: "error", text: err });
    } else {
      keyInput.set("");
      feedback.set({ tone: "success", text: "Pro unlocked. All offline languages are now available." });
    }
  };

  const handleRestore = async () => {
    busy.set(true);
    feedback.set(null);
    try {
      const next = await billing.restorePurchases();
      entitlement.set(next);
      feedback.set({
        tone: "success",
        text: next.tier === "pro" ? "Pro entitlement restored." : "No active Pro purchase found.",
      });
    } catch (err) {
      feedback.set({
        tone: "error",
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      busy.set(false);
    }
  };

  return (
    <Scroll class="flex-1">
      <View class="flex-col gap-4 pb-5">
        <Card class="gap-3">
          <View class="flex-row items-center justify-between">
            <Badge
              label={isPro() ? "Pro Active" : "Free Tier"}
              tone={isPro() ? "success" : "accent"}
            />
            <Text class={`text-xl font-bold ${T.textPrimary} ${T.tabular}`}>
              {APP_CONFIG.PRO_PRICE_DISPLAY}
            </Text>
          </View>

          <View class="gap-1">
            <Text class={`text-base font-semibold ${T.textPrimary}`}>
              One language is free forever. Unlock all offline languages once.
            </Text>
            <Text class={`text-xs leading-5 ${T.textMuted}`}>
              No subscriptions, no cloud servers, and no account required. Licenses are verified offline with Ed25519 and stored in your OS keychain.
            </Text>
          </View>

          <Separator />

          <View class="gap-2">
            <View class="flex-row items-center gap-2">
              <Icon name="check" size={14} class={T.textSuccess} />
              <Text class={`text-xs ${T.textPrimary}`}>
                {models().length > 0
                  ? `All ${models().length} TinyASR offline language packs`
                  : "All TinyASR offline language packs"}
              </Text>
            </View>
            <View class="flex-row items-center gap-2">
              <Icon name="check" size={14} class={T.textSuccess} />
              <Text class={`text-xs ${T.textPrimary}`}>100% local inference with zero audio uploads</Text>
            </View>
            <View class="flex-row items-center gap-2">
              <Icon name="check" size={14} class={T.textSuccess} />
              <Text class={`text-xs ${T.textPrimary}`}>Lifetime desktop updates via signed packages</Text>
            </View>
          </View>

          {!isPro() ? (
            <Button
              variant="primary"
              size="lg"
              accessibilityLabel="Buy KotoVox Pro license"
              onPress={() => void billing.openCheckout()}
            >
              <Icon name="sparkles" size={15} class="text-white" />
              <ButtonLabel>Unlock All Languages</ButtonLabel>
            </Button>
          ) : null}
        </Card>

        {platform.desktop ? (
          <Card class="gap-3">
            <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
              Enter License Key
            </Text>
            <Input
              value={keyInput()}
              onChange={(v) => keyInput.set(v)}
              placeholder="Paste offline license token (<payload>.<signature>)"
              accessibilityLabel="License key"
              testID="license-key-input"
            />
            <Button
              variant="secondary"
              disabled={busy()}
              accessibilityLabel="Activate license key"
              testID="activate-license-btn"
              onPress={() => void handleActivate()}
            >
              <ButtonLabel>{busy() ? "Verifying…" : "Activate License"}</ButtonLabel>
            </Button>
          </Card>
        ) : (
          <Card class="gap-2.5">
            <Button
              variant="secondary"
              disabled={busy()}
              accessibilityLabel="Restore mobile store purchases"
              onPress={() => void handleRestore()}
            >
              <ButtonLabel>{busy() ? "Checking…" : "Restore Purchases"}</ButtonLabel>
            </Button>
          </Card>
        )}

        {feedback() !== null ? (
          <Card
            tone={feedback()?.tone === "error" ? "warning" : "soft"}
            class="py-2.5 px-3.5"
          >
            <Text
              class={`text-xs font-medium ${
                feedback()?.tone === "error" ? T.textWarning : T.textSuccess
              }`}
            >
              {feedback()?.text ?? ""}
            </Text>
          </Card>
        ) : null}
      </View>
    </Scroll>
  );
}
