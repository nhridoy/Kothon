import { Input as BaseInput } from "nsh/base";
import { T } from "./tokens";

export interface InputProps {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  accessibilityLabel?: string;
  testID?: string;
  class?: string;
}

export function Input(props: InputProps) {
  return (
    <BaseInput
      value={props.value}
      onChange={({ value }) => props.onChange(value)}
      placeholder={props.placeholder}
      accessibilityLabel={props.accessibilityLabel}
      testID={props.testID}
      class={`h-9 w-full rounded-control ${T.glassField} px-3 text-sm text-ink-light dark:text-ink-dark placeholder:text-subtle-light dark:placeholder:text-subtle-dark ${T.motionInstant} ${T.focusRing} ${props.class ?? ""}`}
    />
  );
}
