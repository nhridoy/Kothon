import { View } from "nsh";
import { T } from "./tokens";

export function Separator(props: { class?: string }) {
  return <View class={`${T.divider} ${props.class ?? ""}`} />;
}
