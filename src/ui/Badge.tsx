import { Text, View } from "nsh";
import { T } from "./tokens";

export type BadgeTone = "neutral" | "accent" | "success" | "warning" | "recording";

export interface BadgeProps {
  label: string;
  tone?: BadgeTone;
  tabular?: boolean;
  class?: string;
}

const BADGE_TONES: Record<BadgeTone, string> = {
  neutral: "bg-black/5 dark:bg-white/10 text-subtle-light dark:text-subtle-dark",
  accent: "bg-accent-light/12 dark:bg-accent-dark/20 text-accent-light dark:text-accent-dark",
  success: "bg-success/12 text-success",
  warning: "bg-warning/12 text-warning",
  recording: "bg-recording/12 text-recording",
};

export function Badge(props: BadgeProps) {
  const tone = BADGE_TONES[props.tone ?? "neutral"];
  return (
    <View class={`flex-row items-center rounded-full px-2 py-0.5 ${tone} ${props.class ?? ""}`}>
      <Text class={`text-[11px] font-medium ${props.tabular ? T.tabular : ""}`}>{props.label}</Text>
    </View>
  );
}
