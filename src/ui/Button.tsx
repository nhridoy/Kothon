import type { JSX } from "nsh";
import { Text } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { glassInteractive, T } from "./tokens";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger" | "warning" | "recording";
export type ButtonSize = "sm" | "md" | "lg";

export interface ButtonProps {
  variant?: ButtonVariant;
  size?: ButtonSize;
  disabled?: boolean;
  accessibilityLabel?: string;
  testID?: string;
  class?: string;
  onPress?: () => void;
  onPressDown?: () => void;
  onPressUp?: () => void;
  children?: JSX.Element;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  primary: `${T.glassControl} text-white hover:bg-white/10`,
  secondary: `${T.glassControl} text-ink-light dark:text-ink-dark hover:bg-white/15 dark:hover:bg-white/10`,
  ghost: "bg-transparent text-subtle-light dark:text-subtle-dark hover:bg-black/5 dark:hover:bg-white/10 hover:text-ink-light dark:hover:text-ink-dark",
  danger: "glass backdrop-blur-xl corner-round text-recording hover:bg-recording/10",
  warning: `${T.glassControl} text-white hover:bg-white/10`,
  recording: `${T.glassControl} text-recording hover:bg-recording/10`,
};

function variantStyle(variant: ButtonVariant) {
  switch (variant) {
    case "primary":
      return glassInteractive("rgba(37, 99, 235, 0.72)");
    case "warning":
      return glassInteractive("rgba(217, 119, 6, 0.72)");
    case "recording":
      return glassInteractive("rgba(239, 68, 68, 0.16)");
    case "danger":
      return glassInteractive("rgba(239, 68, 68, 0.14)");
    case "secondary":
      return glassInteractive();
    case "ghost":
      return undefined;
  }
}

const SIZE_CLASSES: Record<ButtonSize, string> = {
  sm: "h-7 px-2.5 gap-1.5 rounded-full text-xs font-medium",
  md: "h-9 px-3.5 gap-2 rounded-full text-sm font-medium",
  lg: "h-11 px-5 gap-2 rounded-full text-sm font-semibold",
};

export function Button(props: ButtonProps) {
  const variant = props.variant ?? "secondary";
  return (
    <BaseButton
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      onPress={props.onPress}
      onPressDown={props.onPressDown}
      onPressUp={props.onPressUp}
      style={variantStyle(variant)}
      class={`flex-row items-center justify-center ${VARIANT_CLASSES[variant]} ${SIZE_CLASSES[props.size ?? "md"]} ${T.motionControl} ${T.focusRing} disabled:opacity-45 ${props.class ?? ""}`}
    >
      {props.children}
    </BaseButton>
  );
}

export interface IconButtonProps {
  accessibilityLabel: string;
  variant?: ButtonVariant;
  disabled?: boolean;
  testID?: string;
  onPress?: () => void;
  children?: JSX.Element;
}

export function IconButton(props: IconButtonProps) {
  const variant = props.variant ?? "ghost";
  return (
    <BaseButton
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      onPress={props.onPress}
      style={variantStyle(variant)}
      class={`h-8 w-8 items-center justify-center rounded-full ${VARIANT_CLASSES[variant]} ${T.motionControl} ${T.focusRing} disabled:opacity-40`}
    >
      {props.children}
    </BaseButton>
  );
}

export function ButtonLabel(props: { children: string; class?: string }) {
  return <Text class={props.class}>{props.children}</Text>;
}
