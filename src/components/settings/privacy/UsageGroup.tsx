import { Group, Row, Switch } from "@burrow/ui";
import { api } from "../../../api";
import { useSettings } from "../../../queries/settings";
import { attempt, runBusCommand } from "../../../state/requests";

/** The usage log: on by default, kept on this Mac for a year (ADR 0078). */
export function UsageGroup() {
  const { data: settings } = useSettings();
  if (!settings) return null;
  const setRecording = (recordUsage: boolean) => void attempt(api.privacySet({ ...settings.privacy, recordUsage }), "Could not save the setting");
  return (
    <Group title="Usage" anchor="usage" description="Which commands, pages and windows you use, and when; never what an issue says or what you type.">
      <Switch label="Record usage" anchor="record-usage" description="Kept on this Mac for 12 months, one file a month." checked={settings.privacy.recordUsage} onChange={setRecording} />
      <Row label="Usage log" anchor="usage-log">
        <button type="button" className="btn" onClick={() => runBusCommand("app:usageLog", "Could not show the usage log")}>
          Show Usage Log
        </button>
      </Row>
    </Group>
  );
}
