import { Text, View } from "nsh";
import type { DictationPhase } from "../state/store";
import { glassRegular, T } from "../ui/tokens";

export interface StatusPillProps {
  phase: DictationPhase;
  permissionNeeded: boolean;
}

export function StatusPill(props: StatusPillProps) {
  const mode = () => {
    if (props.permissionNeeded && props.phase === "idle") {
      return {
        label: "Permission Needed",
        text: T.textWarning,
        tint: "rgba(217, 119, 6, 0.18)",
        dot: "bg-warning",
        pulse: false,
      };
    }
    if (props.phase === "listening") {
      return {
        label: "Listening…",
        text: T.textRecording,
        tint: "rgba(239, 68, 68, 0.18)",
        dot: "bg-recording",
        pulse: true,
      };
    }
    if (props.phase === "transcribing") {
      return {
        label: "Transcribing…",
        text: T.textAccent,
        tint: "rgba(59, 130, 246, 0.20)",
        dot: `${T.accentBg}`,
        pulse: true,
      };
    }
    return {
      label: "Idle",
      text: T.textMuted,
      tint: "rgba(120, 120, 128, 0.10)",
      dot: "bg-success",
      pulse: false,
    };
  };

  return (
    <View
      accessibilityLabel={`Status: ${mode().label}`}
      style={glassRegular(mode().tint)}
      class={`glass backdrop-blur-xl flex-row items-center gap-2 self-center rounded-full corner-round px-3.5 py-1.5 ${mode().text} ${T.motionInstant}`}
    >
      <View
        class={`size-2 rounded-full ${mode().dot} ${mode().pulse ? "animate-pulse motion-reduce:animate-none" : ""}`}
      />
      <Text class="text-xs font-semibold tracking-tight">{mode().label}</Text>
    </View>
  );
}
