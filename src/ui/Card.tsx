import type { JSX } from "nsh";
import { View } from "nsh";
import { glassRegular, T } from "./tokens";

export type CardTone = "default" | "soft" | "warning" | "accent";

export interface CardProps {
  tone?: CardTone;
  class?: string;
  children?: JSX.Element;
}

const TONE_CLASSES: Record<CardTone, string> = {
  default: T.card,
  soft: T.cardSoft,
  warning: T.card,
  accent: T.card,
};

export function Card(props: CardProps) {
  const tone = props.tone ?? "default";
  return (
    <View
      class={`${TONE_CLASSES[tone]} p-4 ${props.class ?? ""}`}
      style={
        tone === "warning"
          ? glassRegular("rgba(217, 119, 6, 0.18)")
          : tone === "accent"
            ? glassRegular("rgba(37, 99, 235, 0.16)")
            : undefined
      }
    >
      {props.children}
    </View>
  );
}
