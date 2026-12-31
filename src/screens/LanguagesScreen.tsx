import { List, signal, Text, View } from "nsh";
import { LanguageRow } from "../components/LanguageRow";
import {
  activeError,
  activeTab,
  deleteModelById,
  downloadModelById,
  downloadProgress,
  models,
  useModelById,
} from "../state/store";
import { Card } from "../ui/Card";
import { Input } from "../ui/Input";
import { T } from "../ui/tokens";

export function LanguagesScreen() {
  const query = signal("");

  const filtered = () => {
    const q = query().trim().toLowerCase();
    const list = models();
    if (!q) return list;
    return list.filter(
      (m) =>
        m.name.toLowerCase().includes(q) ||
        m.nativeName.toLowerCase().includes(q) ||
        m.id.toLowerCase().includes(q)
    );
  };

  return (
    <View class="flex-1 flex-col gap-3 pb-4">
      <Input
        value={query()}
        onChange={(v) => query.set(v)}
        placeholder="Search languages (e.g. English, বাংলা, Deutsch)…"
        accessibilityLabel="Search languages"
        testID="language-search"
      />

      {activeError() !== null ? (
        <Card tone="warning" class="py-2.5 px-3.5">
          <Text class={`text-xs ${T.textWarning}`}>{activeError() ?? ""}</Text>
        </Card>
      ) : null}

      <View class="flex-row items-center justify-between px-0.5">
        <Text class={`text-xs ${T.textMuted} ${T.tabular}`}>
          {filtered().length} offline packs
        </Text>
        <Text class={`text-xs ${T.textMuted}`}>
          TinyASR INT4 · SHA-256 verified
        </Text>
      </View>

      <List
        each={filtered()}
        keyExtractor={(item) => item.id}
        estimatedItemSize={68}
        class="flex-1"
        contentClass="gap-2 pb-2"
      >
        {(item) => (
          <LanguageRow
            model={item()}
            progress={downloadProgress()[item().id]}
            onDownload={(id) => void downloadModelById(id)}
            onUse={(id) => void useModelById(id)}
            onDelete={(id) => void deleteModelById(id)}
            onUnlock={() => activeTab.set("upgrade")}
          />
        )}
      </List>
    </View>
  );
}
