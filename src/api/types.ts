// Re-exports the IPC types generated from Rust (`bun run types`); everything defined below is frontend-only.
import type { DiagnosticRow, StatusTone } from "@burrow/ui";
import type { IssuesChanged, JiraActivity, LaunchEvent, LocalChanged, Modes, Nav, Settings, SyncProgress, SyncState, UiState } from "./types.gen";

export type * from "./types.gen";

/** Shortcut overrides by command id; `null` unbinds. Rust: the `Keybindings` alias (a map, so ts-rs can't export it). */
export type Keybindings = Record<string, string | null>;

/** A menu item and its key as `menu_keys` sends it (`burrow_tauri::menu::MenuShortcut`). */
export type { MenuShortcut } from "@burrow/ui";

/** A Settings → Status row as Rust sends it (`burrow_core::status::StatusRow`, which ts-rs can't export):
 *  `DiagnosticsGroups`' row with the bus command its button runs in place of the button. */
export type StatusReportRow = Omit<DiagnosticRow, "action" | "tone"> & { tone: StatusTone; command?: string; commandLabel?: string };

/** What `diagnostics_get` reports: Settings → Status's groups (Rust: `diagnostics::groups::Diagnostics`). */
export interface Diagnostics {
  groups: { title: string; rows: StatusReportRow[] }[];
}

/** Until Rust's state loads. */
export const EMPTY_UI_STATE: UiState = { sidebarHidden: false, activityWidth: null, activityFilter: "all", recentSearches: [] };

/** The app as macOS knows it (the bundle's name and version). */
export interface AppInfo {
  name: string;
  version: string;
}

/** Every event Rust emits (`src-tauri/src/events.rs`) with its payload. */
export interface EventPayloads {
  /** A launch request; Rust holds them until the page calls `launchListen`. */
  launch: LaunchEvent;
  /** The hidden main window was shown again (the Dock icon brought it back). */
  window_opened: null;
  /** Settings were saved, from any window. */
  settings_changed: Settings;
  /** Me mode in every view or where the bookmarks show was switched. */
  modes_changed: Modes;
  /** Shortcut overrides were saved, from any window. */
  keybindings_changed: Keybindings;
  /** To the Settings window: show this page (or section). */
  open_settings: string;
  /** To the main window: show or hide the sidebar. */
  toggle_sidebar: null;
  /** A menu item for something the page does: the id of the page command to run. */
  page_command: string;
  /** Issues in the cache changed. */
  issues_changed: IssuesChanged;
  /** Only these issues' detail changed (history, web links); never `all`. */
  issue_details_changed: IssuesChanged;
  /** Parts of the owner's own setup changed. */
  local_changed: LocalChanged;
  /** The sync engine's state changed. */
  sync_state: SyncState;
  /** A Jira request started or ended. */
  jira_activity: JiraActivity;
  /** A page of a full sync was stored. */
  sync_progress: SyncProgress;
  /** A command outside the page moved the main window (previous/next Space). */
  nav_changed: Nav;
}

export type EventName = keyof EventPayloads;
