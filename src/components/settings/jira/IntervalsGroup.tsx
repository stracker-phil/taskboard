import { useQueryClient } from "@tanstack/react-query";
import type { SyncSettings } from "../../../api";
import { SETTINGS_KEYS, saveSync, useSettings } from "../../../queries/settings";
import { Group, NumberField } from "@burrow/ui";
import { refusalOf } from "../../../state/requests";

type IntervalField = "focusedMinutes" | "backgroundMinutes" | "keepDoneDays";

/** The bounds Rust checks (`SyncSettings::validate`). */
const FIELDS: { field: IntervalField; label: string; anchor: string; suffix: string; min: number; max: number }[] = [
  { field: "focusedMinutes", label: "While Taskboard is in front", anchor: "interval-front", suffix: "minutes", min: 1, max: 60 },
  { field: "backgroundMinutes", label: "In the background", anchor: "interval-background", suffix: "minutes", min: 5, max: 120 },
  { field: "keepDoneDays", label: "Keep done issues", anchor: "keep-done", suffix: "days", min: 7, max: 365 },
];

/** Sync → Intervals: how often Taskboard asks Jira for changes, and how long done issues stay. A value Rust
 *  refuses stays in its field with Rust's reason. */
export function IntervalsGroup() {
  const client = useQueryClient();
  const { data: settings } = useSettings();
  if (!settings) return null;
  const { sync } = settings;

  const save = (patch: Partial<SyncSettings>) =>
    saveSync(client, patch).then(
      () => {
        void client.invalidateQueries({ queryKey: SETTINGS_KEYS.scope });
        return null;
      },
      (e: unknown) => refusalOf(e, "Could not save the sync settings"),
    );

  return (
    <Group title="Intervals" anchor="intervals" description="How often Taskboard asks Jira for changes.">
      {FIELDS.map(({ field, ...props }) => (
        <NumberField key={field} {...props} value={sync[field]} onCommit={(value) => save({ [field]: value })} />
      ))}
    </Group>
  );
}
