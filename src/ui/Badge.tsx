import { Text, View } from "nsh";
import { glassRegular, T } from "./tokens";

export type BadgeTone = "neutral" | "accent" | "success" | "warning" | "recording";

export interface BadgeProps {
  label: string;
  tone?: BadgeTone;
  tabular?: boolean;
  class?: string;
}

const BADGE_TONES: Record<BadgeTone, { text: string; tint: string }> = {
  neutral: { text: "text-subtle-light dark:text-subtle-dark", tint: "rgba(120, 120, 128, 0.14)" },
  accent: { text: T.textAccent, tint: "rgba(59, 130, 246, 0.22)" },
  success: { text: T.textSuccess, tint: "rgba(22, 163, 74, 0.20)" },
  warning: { text: T.textWarning, tint: "rgba(217, 119, 6, 0.20)" },
  recording: { text: T.textRecording, tint: "rgba(239, 68, 68, 0.20)" },
};

export function Badge(props: BadgeProps) {
  const tone = BADGE_TONES[props.tone ?? "neutral"];
  return (
    <View
      class={`glass backdrop-blur-xl flex-row items-center rounded-full corner-round px-2 py-0.5 ${tone.text} ${props.class ?? ""}`}
      style={glassRegular(tone.tint)}
    >
      <Text class={`text-[11px] font-medium ${props.tabular ? T.tabular : ""}`}>{props.label}</Text>
    </View>
  );
}
