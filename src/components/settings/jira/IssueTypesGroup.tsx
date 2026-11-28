import { useId } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { saveSync, useIssueTypes, useSettings } from "../../../queries/settings";
import { ValuePicker } from "../../../shell/toolbar/ValuePicker";
import { fail } from "../../../state/store";
import { Group, Row } from "../controls";

/** Sync → Issue types: types Taskboard doesn't copy at all, whatever the scope. */
export function IssueTypesGroup() {
  const client = useQueryClient();
  const id = useId();
  const { data: settings } = useSettings();
  const { data: types = [] } = useIssueTypes();
  if (!settings) return null;
  const { sync } = settings;

  // The picker's selection lags while a save is out, so only its tick is applied to the newest settings.
  const save = (picked: string[]) => {
    const added = picked.filter((type) => !sync.excludedTypes.includes(type));
    const removed = sync.excludedTypes.filter((type) => !picked.includes(type));
    const excludedTypes = (current: string[]) => {
      const kept = new Set([...current.filter((type) => !removed.includes(type)), ...added]);
      return [...types.filter((type) => kept.has(type)), ...[...kept].filter((type) => !types.includes(type))];
    };
    return saveSync(client, (newest) => ({ excludedTypes: excludedTypes(newest.excludedTypes) })).catch((e: unknown) => fail(e, "Could not save the issue types"));
  };

  return (
    <Group title="Issue types" anchor="issue-types" description="Types you don't need, such as test management issues.">
      <Row label="Leave out" anchor="leave-out" htmlFor={id} description="Not copied, listed or counted; the copies Taskboard has go at once.">
        <ValuePicker id={id} choices={types.map((name) => ({ id: name, name }))} selected={sync.excludedTypes} placeholder="None" onChange={(values) => void save(values)} />
      </Row>
    </Group>
  );
}
