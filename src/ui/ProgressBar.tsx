import { View } from "nsh";
import { T } from "./tokens";

export interface ProgressBarProps {
  percent: number;
  class?: string;
}

export function ProgressBar(props: ProgressBarProps) {
  const pct = () => Math.max(0, Math.min(100, Math.round(props.percent)));
  return (
    <View class={`glass backdrop-blur-xl h-1.5 w-full overflow-hidden rounded-full corner-round ${props.class ?? ""}`}>
      <View
        style={{ width: `${pct()}%` }}
        class={`h-full rounded-full ${T.accentBg} transition-all duration-180 motion-reduce:transition-none`}
      />
    </View>
  );
}
