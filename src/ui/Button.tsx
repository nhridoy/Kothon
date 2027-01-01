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
  primary: "bg-accent-light dark:bg-accent-dark text-white hover:bg-accent-hover-light dark:hover:bg-accent-hover-dark rounded-control",
  secondary: "bg-card-light dark:bg-card-dark text-ink-light dark:text-ink-dark border border-line-light dark:border-line-dark hover:bg-black/5 dark:hover:bg-white/10 rounded-control",
  ghost: "bg-transparent text-subtle-light dark:text-subtle-dark hover:bg-black/5 dark:hover:bg-white/10 hover:text-ink-light dark:hover:text-ink-dark rounded-control",
  danger: "bg-transparent text-recording hover:bg-recording/10 rounded-control",
  warning: "bg-warning text-white hover:opacity-90 rounded-control",
  recording: "bg-recording/10 text-recording hover:bg-recording/15 rounded-control",
};

function variantStyle(variant: ButtonVariant) {
  return undefined;
}

const SIZE_CLASSES: Record<ButtonSize, string> = {
  sm: "h-7 px-2.5 gap-1.5 rounded-control text-xs font-medium",
  md: "h-9 px-3.5 gap-2 rounded-control text-sm font-medium",
  lg: "h-11 px-5 gap-2 rounded-control text-sm font-semibold",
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
