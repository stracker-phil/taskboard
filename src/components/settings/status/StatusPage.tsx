import { useQuery, useQueryClient } from "@tanstack/react-query";
import { DiagnosticsGroups, type DiagnosticGroup, type StatusTone } from "@burrow/ui";
import { api, type DiagnosticRow, type Diagnostics } from "../../../api";
import { SYNC_KEY } from "../../../queries/sync";
import { attempt } from "../../../state/requests";

/** Under the sync's key, so a sync state change reads it again. */
const DIAGNOSTICS_KEY = [...SYNC_KEY, "diagnostics"] as const;

const TONES: Record<DiagnosticRow["tone"], StatusTone> = { ok: "ok", warn: "warning", error: "error", info: "info" };

/** The groups `diagnostics_get` reports, as the search finds them; their rows are values, not settings. */
export const STATUS_GROUPS = [
  { id: "status", title: "Jira" },
  { id: "status-sync", title: "Sync" },
  { id: "status-mac", title: "This Mac" },
  { id: "status-sent", title: "Changes Sent to Jira" },
];

/** Rust's report as Status groups, a row's bus command as the button after its value. */
function groupsOf(data: Diagnostics, onRan: () => void): DiagnosticGroup[] {
  const run = async (command: string, label: string) => {
    await attempt(api.runCommand(command), `Could not run ${label}`);
    onRan();
  };
  return data.groups.map((group) => ({
    title: group.title,
    anchor: STATUS_GROUPS.find((known) => known.title === group.title)?.id,
    rows: group.rows.map(({ label, value, tone, copyText, command, commandLabel }) => ({
      label,
      value,
      tone: TONES[tone],
      copyText: copyText ?? undefined,
      action: command && commandLabel && (
        <button type="button" className="btn" onClick={() => void run(command, commandLabel)}>
          {commandLabel}
        </button>
      ),
    })),
  }));
}

/** Settings → Status: what the connection, the sync and this Mac report, read again when the window comes back. */
export function StatusPage() {
  const client = useQueryClient();
  const { data, error } = useQuery({ queryKey: DIAGNOSTICS_KEY, queryFn: api.diagnosticsGet, refetchOnWindowFocus: "always", meta: { quiet: true } });
  const reload = () => void client.invalidateQueries({ queryKey: DIAGNOSTICS_KEY });
  if (error && !data) return <p className="settings-empty" role="alert">{String((error as { message?: string }).message ?? error)}</p>;
  return data ? <DiagnosticsGroups groups={groupsOf(data, reload)} /> : null;
}
