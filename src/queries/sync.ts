import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api, type LocalDays, type SyncProgress, type SyncState } from "../api";
import { formatLocalTime } from "../lib/time";

export const SYNC_KEY = ["sync"] as const;

/** The sync state and what the cache holds per tracked project; `sync_state` and `issues_changed` refresh it. */
export const useSyncOverview = () => useQuery({ queryKey: SYNC_KEY, queryFn: api.syncOverview, meta: { failure: "Could not load the sync status" } });

/** The latest `sync_progress` per project id of the running full sync; empty once the sync stops. */
export function useSyncProgress(): Record<string, SyncProgress> {
  const [progress, setProgress] = useState<Record<string, SyncProgress>>({});
  useEffect(() => {
    const unlisten = [
      api.listen("sync_progress", (p) => setProgress((prev) => ({ ...prev, [p.projectId]: p }))),
      api.listen("sync_state", (s) => {
        if (s.state !== "running") setProgress({});
      }),
    ];
    return () => unlisten.forEach((p) => void p.then((fn) => fn()).catch(() => {}));
  }, []);
  return progress;
}

/** One line for the sync state: "Synced at …", "Syncing…", "Offline since …" or Rust's message. */
export function describeSyncState(state: SyncState, days: LocalDays | undefined): string {
  switch (state.state) {
    case "idle":
      return state.lastOk ? `Synced at ${formatLocalTime(state.lastOk, days)}` : "Not synced yet";
    case "running":
      return "Syncing…";
    case "offline":
      return `Offline since ${formatLocalTime(state.since, days)}`;
    case "error":
    case "paused":
      return state.message;
  }
}

/** What Taskboard is asking Jira right now, oldest first; follows `jira_activity`. */
export function useJiraActivity(): string[] {
  const [doing, setDoing] = useState<string[]>([]);
  useEffect(() => {
    let live = true;
    const unlisten = api.listen("jira_activity", (activity) => setDoing(activity.doing));
    void api
      .jiraActivity()
      .then((activity) => live && setDoing(activity.doing))
      .catch(() => {});
    return () => {
      live = false;
      void unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);
  return doing;
}
