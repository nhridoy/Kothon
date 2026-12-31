import { Text, View } from "nsh";
import { livePreview, voiceBars } from "../state/store";
import { glassRegular, T } from "../ui/tokens";

const BAR_HEIGHT = 36;

/**
 * Floating bottom-center voice input overlay. Shows a live transcript bubble
 * while speech is recognized, above a waveform pill that follows the
 * microphone input level. Shown in its own transparent, click-through window.
 */
export function VoiceIndicator() {
  return (
    <View
      class="flex-1 items-center justify-end gap-2"
      style={{ backgroundColor: "transparent" }}
      accessibilityLabel="Voice input active"
    >
      <If when={livePreview().trim().length > 0}>
        <View
          style={glassRegular("rgba(120, 120, 128, 0.14)")}
          class="glass backdrop-blur-xl max-w-80 rounded-card corner-round px-4 py-2.5"
        >
          <Text
            class={`text-sm leading-5 ${T.textPrimary}`}
            style={{ numberOfLines: 4, textOverflow: "ellipsis-start" }}
          >
            {livePreview()}
          </Text>
        </View>
      </If>

      <View
        style={glassRegular("rgba(120, 120, 128, 0.14)")}
        class="glass backdrop-blur-xl flex-row items-center justify-center gap-1.5 rounded-full corner-round px-5 py-3"
      >
        <Each of={voiceBars()} key="index">
          {(bar) => (
            <View
              class="w-1.5 rounded-full bg-recording"
              style={{
                height: BAR_HEIGHT,
                transform: [{ scaleY: bar() }],
              }}
            />
          )}
        </Each>
      </View>
    </View>
  );
}
