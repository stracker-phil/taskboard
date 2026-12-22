import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { api } from "../../../api";
import { FIELD_CHOICES_KEY, useFieldChoices } from "../../../queries/views";
import { fail } from "../../../state/store";
import { Group, SettingsFilter } from "@burrow/ui";
import { type MatrixRow, SettingsMatrix } from "../SettingsMatrix";

const COLUMNS = [
  { key: "list", header: "List" },
  { key: "detail", header: "Detail" },
];

/** Every custom field of the site, with its Jira id, against where it shows in every Space; the search matches names
 *  and ids; rows keep their order while ticked. */
export function CustomFieldsPage() {
  const client = useQueryClient();
  const { data: fields } = useFieldChoices();
  const [search, setSearch] = useState("");
  const needle = search.trim().toLowerCase();
  const shown = (fields ?? []).filter((field) => !needle || field.name.toLowerCase().includes(needle) || field.id.toLowerCase().includes(needle));

  const toggle = (fieldId: string, place: string, on: boolean) => {
    const field = shown.find((f) => f.id === fieldId);
    if (!field) return;
    void api.fieldChoiceSet(field.id, place === "list" ? on : field.inList, place === "detail" ? on : field.inDetail).then(
      (saved) => client.setQueryData(FIELD_CHOICES_KEY, saved),
      (e: unknown) => fail(e, "Could not change the custom field"),
    );
  };
  const rows: MatrixRow[] = shown.map((field) => ({
    key: field.id,
    header: (
      <>
        <span className="team-row__name">{field.name}</span>
        <span className="settings-matrix__kind">{field.kind}</span>
      </>
    ),
    detail: field.id,
    cells: [
      { checked: field.inList, label: `${field.name} in the list` },
      { checked: field.inDetail, label: `${field.name} in the Issue view` },
    ],
  }));

  return (
    <Group description="Pick where each Jira field shows. Fields without a box are hidden and never downloaded. A Space can hide a field again in its settings.">
      {fields && fields.length === 0 ? (
        <div className="settings-row">
          <span className="settings-empty">Custom fields appear after the first sync.</span>
        </div>
      ) : (
        <div className="settings-row settings-list-search">
          <SettingsFilter label="Search fields by name or id" placeholder="Search fields by name or id" value={search} onChange={setSearch} />
        </div>
      )}
      {needle && shown.length === 0 && (
        <div className="settings-row">
          <span className="settings-empty">No field matches “{search.trim()}”.</span>
        </div>
      )}
      {rows.length > 0 && <SettingsMatrix corner="Field" detail="Field ID" columns={COLUMNS} rows={rows} onToggle={toggle} />}
    </Group>
  );
}
