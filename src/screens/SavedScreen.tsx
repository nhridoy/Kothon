import { Scroll, Text, View } from "nsh";
import {
  addNote,
  cancelEditNote,
  commitEditNote,
  deleteNoteById,
  draftNote,
  editingNoteId,
  editingNoteText,
  notes,
  startEditNote,
} from "../state/store";
import { Button, ButtonLabel } from "../ui/Button";
import { Card } from "../ui/Card";
import { Icon } from "../ui/Icon";
import { Input } from "../ui/Input";
import { T } from "../ui/tokens";

function formatSavedTime(ms: number): string {
  const d = new Date(ms);
  if (Number.isNaN(d.getTime())) return "";
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  const month = d.getMonth() + 1;
  const day = d.getDate();
  return `${month}/${day} ${hh}:${mm}`;
}

export function SavedScreen() {
  return (
    <Scroll class="flex-1">
      <View class="flex-col gap-4 pb-5">
        <Card class="gap-3">
          <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
            Saved Notes
          </Text>
          <Text class={`text-xs ${T.textMuted}`}>
            Keep a transcript or write a note. Notes save themselves to a file on this computer and never leave your device.
          </Text>
          <View class="flex-row items-center gap-2">
            <View class="flex-1">
              <Input
                value={draftNote()}
                onChange={(value) => draftNote.set(value)}
                placeholder="Write a note…"
                accessibilityLabel="New note"
              />
            </View>
            <Button
              size="sm"
              variant="primary"
              accessibilityLabel="Add note"
              onPress={() => void addNote()}
            >
              <Icon name="plus" size={13} class="text-white" />
              <ButtonLabel>Add</ButtonLabel>
            </Button>
          </View>
        </Card>

        <Card class="gap-3">
          <View class="flex-row items-center justify-between">
            <Text class={`text-xs font-semibold uppercase tracking-wide ${T.textMuted}`}>
              Notes
            </Text>
            <Text class={`text-[11px] ${T.textMuted} ${T.tabular}`}>
              {notes().length}
            </Text>
          </View>

          {notes().length === 0 ? (
            <View class="items-center py-6 gap-1">
              <Text class={`text-sm font-medium ${T.textPrimary}`}>No saved notes</Text>
              <Text class={`text-xs text-center ${T.textMuted}`}>
                Write a note above to keep it for later.
              </Text>
            </View>
          ) : (
            <View class="flex-col gap-2">
              <Each of={notes()} key={(note) => String(note.id)}>
                {(note) => (
                  <View class={`rounded-control ${T.glassSoft} p-3 gap-1.5`}>
                    {editingNoteId() === note().id ? (
                      <View class="gap-2">
                        <Input
                          value={editingNoteText()}
                          onChange={(value) => editingNoteText.set(value)}
                          accessibilityLabel="Edit note"
                        />
                        <View class="flex-row items-center gap-1.5">
                          <Button
                            size="sm"
                            variant="primary"
                            accessibilityLabel="Save note"
                            onPress={() => void commitEditNote()}
                          >
                            <Icon name="check" size={13} class="text-white" />
                            <ButtonLabel>Save</ButtonLabel>
                          </Button>
                          <Button
                            size="sm"
                            variant="ghost"
                            accessibilityLabel="Cancel editing note"
                            onPress={cancelEditNote}
                          >
                            <ButtonLabel>Cancel</ButtonLabel>
                          </Button>
                        </View>
                      </View>
                    ) : (
                      <Text class={`text-sm leading-5 select-text ${T.textPrimary}`}>
                        {note().text}
                      </Text>
                    )}
                    <View class="flex-row items-center justify-between gap-2">
                      <Text class={`text-[11px] ${T.textMuted} ${T.tabular}`}>
                        {formatSavedTime(note().updatedAt)}
                      </Text>
                      <View class="flex-row items-center gap-0.5">
                        <Button
                          size="sm"
                          variant="ghost"
                          accessibilityLabel="Edit note"
                          onPress={() => startEditNote(note())}
                        >
                          <Icon name="pencil" size={13} class={T.textMuted} />
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          accessibilityLabel="Delete note"
                          onPress={() => void deleteNoteById(note().id)}
                        >
                          <Icon name="trash" size={13} class={T.textMuted} />
                        </Button>
                      </View>
                    </View>
                  </View>
                )}
              </Each>
            </View>
          )}
        </Card>
      </View>
    </Scroll>
  );
}
