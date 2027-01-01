import { Switch as BaseSwitch } from "nsh/base";
import { T } from "./tokens";

export interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  accessibilityLabel: string;
}

export function Switch(props: SwitchProps) {
  return (
    <BaseSwitch
      checked={props.checked}
      disabled={props.disabled}
      accessibilityLabel={props.accessibilityLabel}
      onChange={({ checked }) => props.onChange(checked)}
      class={`flex-row items-center ${T.focusRing} rounded-full disabled:opacity-45`}
      trackClass={`h-6 w-10 rounded-full p-0.5 transition-colors duration-180 motion-reduce:transition-none ${
        props.checked ? "bg-accent-light dark:bg-accent-dark" : "bg-black/15 dark:bg-white/20"
      }`}
      thumbClass="size-5 rounded-full bg-white corner-round shadow-sm transition-transform duration-180 ease-settle motion-reduce:transition-none checked:translate-x-4"
    />
  );
}
