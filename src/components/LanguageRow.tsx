import { Text, View } from "nsh";
import type { ModelStatus } from "../services/bridge";
import { formatBytes } from "../state/store";
import { Badge } from "../ui/Badge";
import { Button, ButtonLabel, IconButton } from "../ui/Button";
import { Icon } from "../ui/Icon";
import { ProgressBar } from "../ui/ProgressBar";
import { T } from "../ui/tokens";

export interface LanguageRowProps {
  model: ModelStatus;
  progress: number | undefined;
  onDownload: (id: string) => void;
  onUse: (id: string) => void;
  onDelete: (id: string) => void;
  onUnlock: () => void;
}

export function LanguageRow(props: LanguageRowProps) {
  const isDownloading = () => props.progress !== undefined;

  return (
    <View
      class={`flex-col gap-2.5 ${T.card} px-3.5 py-3 hover:bg-white/10 ${T.motionInstant}`}
    >
      <View class="flex-row items-center justify-between gap-3">
        <View class="flex-1 min-w-0 gap-0.5">
          <View class="flex-row items-center gap-2">
            <Text class={`text-sm font-semibold truncate ${T.textPrimary}`}>
              {props.model.name}
            </Text>
            {props.model.active ? <Badge label="Active" tone="success" /> : null}
            {!props.model.active && props.model.downloaded ? (
              <Badge label="Installed" tone="neutral" />
            ) : null}
            {props.model.locked && !props.model.downloaded ? (
              <Badge label="Pro" tone="warning" />
            ) : null}
          </View>
          <View class="flex-row items-center gap-2">
            <Text class={`text-xs truncate ${T.textMuted}`}>
              {props.model.nativeName}
            </Text>
            <Text class={`text-xs ${T.textMuted} ${T.tabular}`}>
              · {formatBytes(props.model.sizeBytes)}
            </Text>
          </View>
        </View>

        <View class="flex-row items-center gap-1.5">
          {isDownloading() ? (
            <Text class={`text-xs font-medium ${T.textAccent} ${T.tabular}`}>
              {props.progress ?? 0}%
            </Text>
          ) : null}

          {!isDownloading() && props.model.downloaded && props.model.active ? (
            <IconButton
              accessibilityLabel={`Delete ${props.model.name}`}
              variant="ghost"
              onPress={() => props.onDelete(props.model.id)}
            >
              <Icon name="trash" size={14} class={T.textMuted} />
            </IconButton>
          ) : null}

          {!isDownloading() && props.model.downloaded && !props.model.active ? (
            <View class="flex-row items-center gap-1.5">
              <Button
                size="sm"
                variant="secondary"
                accessibilityLabel={`Use ${props.model.name}`}
                onPress={() => props.onUse(props.model.id)}
              >
                <ButtonLabel>Use</ButtonLabel>
              </Button>
              <IconButton
                accessibilityLabel={`Delete ${props.model.name}`}
                variant="ghost"
                onPress={() => props.onDelete(props.model.id)}
              >
                <Icon name="trash" size={14} class={T.textMuted} />
              </IconButton>
            </View>
          ) : null}

          {!isDownloading() && !props.model.downloaded && props.model.locked ? (
            <Button
              size="sm"
              variant="warning"
              accessibilityLabel={`Unlock ${props.model.name}`}
              onPress={props.onUnlock}
            >
              <Icon name="lock" size={12} class="text-white" />
              <ButtonLabel>Unlock</ButtonLabel>
            </Button>
          ) : null}

          {!isDownloading() && !props.model.downloaded && !props.model.locked ? (
            <Button
              size="sm"
              variant="primary"
              accessibilityLabel={`Download ${props.model.name}`}
              onPress={() => props.onDownload(props.model.id)}
            >
              <Icon name="download" size={12} class="text-white" />
              <ButtonLabel>Download</ButtonLabel>
            </Button>
          ) : null}
        </View>
      </View>

      {isDownloading() ? <ProgressBar percent={props.progress ?? 0} /> : null}
    </View>
  );
}
