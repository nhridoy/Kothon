import type { JSX } from "nsh";
import { View } from "nsh";
import { T } from "./tokens";

export type CardTone = "default" | "soft" | "warning" | "accent";

export interface CardProps {
  tone?: CardTone;
  class?: string;
  children?: JSX.Element;
}

const TONE_CLASSES: Record<CardTone, string> = {
  default: T.card,
  soft: T.cardSoft,
  warning: "bg-warning/10 border border-warning/30 rounded-card",
  accent: "bg-accent-light/10 dark:bg-accent-dark/15 border border-accent-light/30 dark:border-accent-dark/30 rounded-card",
};

export function Card(props: CardProps) {
  const tone = props.tone ?? "default";
  return (
    <View
      class={`${TONE_CLASSES[tone]} p-4 ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  );
}
