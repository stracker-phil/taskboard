import { useEffect } from "react";
import { useQueryClient, type QueryKey } from "@tanstack/react-query";
import { api, type EventName, type EventPayloads, type IssuesChanged } from "../api";
import { invalidate, refetchHidden } from "./queryClient";
import { SETTINGS_KEYS } from "./settings";
import { NAV_KEY, SIDEBAR_KEY, VIEWS_KEY } from "./sidebar";
import { LOCAL_DAYS_KEY } from "./localDays";
import { SYNC_KEY } from "./sync";
import { ISSUE_KEY, issueKey } from "./issues";
import { MODES_KEY } from "./modes";
import { INBOX_COUNT_KEY, INBOX_KEY } from "../inbox/queries";
import { PINS_KEY } from "./pins";
import { COLUMNS_KEY, FIELD_CHOICES_KEY, FILTER_OPTIONS_KEY, LIST_CONDITIONS_KEY, MATCH_COUNT_KEY, SPACE_CONFIG_KEY, STATUS_STYLES_KEY, TEAM_KEY, VIEW_ROWS_KEY } from "./views";

const issueKeys = ({ ids }: IssuesChanged): QueryKey[] => ids.map(issueKey);
/** One issue's key (`issueKey`), not `ISSUE_KEY` for all of them. */
const isOneIssue = (key: QueryKey) => key[0] === ISSUE_KEY[0] && key.length === 2;

/** Everything an issue in the cache can show up in; a cache reset (`all`) also empties the project list. */
const ANY_ISSUE: QueryKey[] = [SETTINGS_KEYS.projects, SETTINGS_KEYS.scope, SYNC_KEY, SIDEBAR_KEY, VIEW_ROWS_KEY, MATCH_COUNT_KEY, COLUMNS_KEY, FIELD_CHOICES_KEY, STATUS_STYLES_KEY, LIST_CONDITIONS_KEY, FILTER_OPTIONS_KEY, ISSUE_KEY, PINS_KEY, TEAM_KEY, INBOX_KEY, INBOX_COUNT_KEY];

type Invalidation<E extends EventName> = QueryKey[] | ((payload: EventPayloads[E]) => QueryKey[]);

/** The query keys each Rust event makes stale, or how its payload names them. Features add their events and
 *  keys here. */
export const INVALIDATIONS: { [E in EventName]?: Invalidation<E> } = {
  // Me mode's rules change which rows a view shows.
  settings_changed: [LOCAL_DAYS_KEY, SETTINGS_KEYS.settings, SETTINGS_KEYS.connection, SETTINGS_KEYS.scope, SETTINGS_KEYS.capabilities, VIEW_ROWS_KEY, MATCH_COUNT_KEY],
  // Tracking a project changes the Spaces. A deleted list or view moves the place, so Rust's place is asked
  // again too. Rows depend on the lists, the views, the Spaces and the status styles.
  // Last views and interactions only change rows and counts.
  local_changed: ({ parts }) =>
    parts.length > 0 && parts.every((part) => part === "activity")
      ? [VIEW_ROWS_KEY, MATCH_COUNT_KEY, SIDEBAR_KEY]
      : [SETTINGS_KEYS.projects, SETTINGS_KEYS.scope, SIDEBAR_KEY, VIEWS_KEY, NAV_KEY, VIEW_ROWS_KEY, MATCH_COUNT_KEY, COLUMNS_KEY, SPACE_CONFIG_KEY, FIELD_CHOICES_KEY, STATUS_STYLES_KEY, LIST_CONDITIONS_KEY, FILTER_OPTIONS_KEY, ISSUE_KEY, PINS_KEY, TEAM_KEY],
  // Named issues change their rows, the counts, their own detail and who is on a team; filter options, columns and
  // styles stay.
  issues_changed: (event) =>
    event.all ? ANY_ISSUE : [VIEW_ROWS_KEY, MATCH_COUNT_KEY, SIDEBAR_KEY, PINS_KEY, SETTINGS_KEYS.projects, SYNC_KEY, TEAM_KEY, INBOX_KEY, INBOX_COUNT_KEY, ...issueKeys(event)],
  issue_details_changed: issueKeys,
  // A mode changes every view's rows and the sidebar's counts.
  modes_changed: [MODES_KEY, VIEW_ROWS_KEY, MATCH_COUNT_KEY, SIDEBAR_KEY],
  sync_state: [SYNC_KEY],
  keybindings_changed: [SETTINGS_KEYS.keybindings],
};

/** Subscribes to every event of `INVALIDATIONS` while mounted; `nav_changed` carries the new place itself. */
export function useEvents() {
  const client = useQueryClient();
  useEffect(() => {
    const unlisten = Object.entries(INVALIDATIONS).map(([event, invalidation]) =>
      api.listen(event as EventName, (payload) => {
        const keys = typeof invalidation === "function" ? (invalidation as (p: unknown) => QueryKey[])(payload) : invalidation;
        // A sync names hundreds of issues at once: one pass over the cache finds the few that are open.
        const [issues, others] = [keys.filter(isOneIssue), keys.filter((key) => !isOneIssue(key))];
        for (const queryKey of others) invalidate(client, { queryKey });
        if (issues.length === 0) return;
        const ids = new Set(issues.map((key) => key[1]));
        invalidate(client, { predicate: ({ queryKey }) => queryKey[0] === ISSUE_KEY[0] && ids.has(queryKey[1]) });
      }),
    );
    unlisten.push(api.listen("nav_changed", (nav) => client.setQueryData(NAV_KEY, nav)));
    const onVisibility = () => refetchHidden(client);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      document.removeEventListener("visibilitychange", onVisibility);
      unlisten.forEach((p) => void p.then((fn) => fn()).catch(() => {}));
    };
  }, [client]);
}
