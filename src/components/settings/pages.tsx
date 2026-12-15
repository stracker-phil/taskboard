/** The Settings pages in list order and the rows the search finds on them; ids are what `open_settings` names. */
import { Activity, Bell, CircleDot, FolderKanban, Info, Keyboard, LayoutGrid, Palette, PlugZap, RefreshCw, ShieldCheck, SlidersHorizontal, TextCursorInput, Users, type LucideIcon } from "lucide-react";
import { listPageCommands, type SettingsPage, type SettingsRow } from "@burrow/ui";
import type { MenuShortcut } from "../../api";
import { AppearancePage } from "./AppearancePage";
import { AboutPage } from "./AboutPage";
import { BehaviorPage } from "./BehaviorPage";
import { NotificationsPage } from "./notifications/NotificationsPage";
import { PrivacyPage } from "./privacy/PrivacyPage";
import { shortcutRows, ShortcutsPage } from "./ShortcutsPage";
import { ConnectionPage } from "./jira/ConnectionPage";
import { ProjectsPage } from "./jira/ProjectsPage";
import { SpaceDetail, SpacesPage } from "./jira/SpacesPage";
import { StatusesPage } from "./jira/StatusesPage";
import { CustomFieldsPage } from "./jira/CustomFieldsPage";
import { SyncPage } from "./jira/SyncPage";
import { TeamPage } from "./jira/TeamPage";
import { STATUS_GROUPS, StatusPage } from "./status/StatusPage";

const CONNECTION_ROWS: readonly SettingsRow[] = [
  { id: "site", title: "Jira site" },
  { id: "site-url", title: "Site URL", keywords: ["address", "atlassian"] },
  { id: "email", title: "Email", keywords: ["account"] },
  { id: "api-token", title: "API token", keywords: ["password", "keychain"] },
  { id: "token-kind", title: "Token kind", keywords: ["classic", "scoped"] },
  { id: "cloud-id", title: "Cloud ID", under: "token-kind" },
  { id: "token", title: "Token" },
  { id: "token-expires", title: "Expires on", keywords: ["expiry", "token"] },
  { id: "scopes", title: "Token scopes", keywords: ["permissions"] },
  { id: "reads", title: "What Taskboard reads" },
  { id: "changes", title: "Changes", keywords: ["write", "edit"] },
  { id: "allow-changes", title: "Allow changes to Jira", keywords: ["write", "read-only"] },
];

const SYNC_ROWS: readonly SettingsRow[] = [
  { id: "scope", title: "Scope" },
  { id: "scope-query", title: "Query", keywords: ["jql", "scope"] },
  { id: "issue-types", title: "Issue types" },
  { id: "leave-out", title: "Leave out", keywords: ["issue types", "exclude"] },
  { id: "intervals", title: "Intervals", keywords: ["how often"] },
  { id: "interval-front", title: "While Taskboard is in front", keywords: ["interval", "minutes"] },
  { id: "interval-background", title: "In the background", keywords: ["interval", "minutes"] },
  { id: "keep-done", title: "Keep done issues", keywords: ["days", "closed"] },
  { id: "synced", title: "Synced" },
  { id: "sync-state", title: "Sync", keywords: ["sync now", "last sync"] },
];

const NOTIFICATION_ROWS: readonly SettingsRow[] = [
  { id: "which-issues", title: "Which issues" },
  { id: "notify-allIssues", title: "All issues in my Spaces" },
  { id: "notify-involved", title: "Only issues I'm involved in" },
  { id: "notify-assigned", title: "Assigned to me" },
  { id: "notify-reported", title: "Created by me", keywords: ["reporter"] },
  { id: "notify-peopleFields", title: "Named in a people field", keywords: ["user field"] },
  { id: "notify-types", title: "Issue types" },
  { id: "ignore-automations", title: "Ignore changes made by automations", keywords: ["bots", "apps"] },
  { id: "notify-about", title: "Notify me about", keywords: ["mentions", "comments", "macos"] },
];

const pageIcon = (Icon: LucideIcon) => <Icon size={14} />;

/** The pages; `menuKeys` (the menu's fixed keys) join the Shortcuts page's search rows.
 *  spaces.keywords: the search finds a Space's own settings, which open from its row.
 *  shortcuts.rows: a getter, read on every search, as the commands register after this module loads. */
export const settingsPages = (menuKeys: readonly MenuShortcut[]): readonly SettingsPage[] => [
  { id: "connection", group: "Jira", title: "Connection", icon: pageIcon(PlugZap), keywords: ["account", "login"], rows: CONNECTION_ROWS, component: ConnectionPage },
  {
    id: "privacy",
    group: "Jira",
    title: "Privacy & Data",
    icon: pageIcon(ShieldCheck),
    rows: [
      { id: "cache", title: "Jira data" },
      { id: "cache-memory", title: "Jira data in memory", keywords: ["refetch", "cache"] },
      { id: "data-folder", title: "Data", keywords: ["data folder"] },
      { id: "usage", title: "Usage" },
      { id: "record-usage", title: "Record usage", keywords: ["usage log", "statistics"] },
      { id: "usage-log", title: "Usage log", keywords: ["show usage log"] },
    ],
    component: PrivacyPage,
  },
  { id: "projects", group: "Jira", title: "Projects", icon: pageIcon(FolderKanban), keywords: ["track"], rows: [{ id: "jira-projects", title: "Jira projects", keywords: ["refresh", "track"] }], component: ProjectsPage },
  { id: "sync", group: "Jira", title: "Sync", icon: pageIcon(RefreshCw), rows: SYNC_ROWS, component: SyncPage },
  {
    id: "spaces",
    group: "Workspace",
    title: "Spaces",
    icon: pageIcon(LayoutGrid),
    keywords: ["layouts", "client", "space accent", "space statuses", "space custom fields", "space team"],
    component: SpacesPage,
    detail: { title: () => "Space Settings", component: SpaceDetail },
  },
  { id: "team", group: "Workspace", title: "Team", icon: pageIcon(Users), keywords: ["people", "members", "assignees"], component: TeamPage },
  { id: "statuses", group: "Workspace", title: "Statuses", icon: pageIcon(CircleDot), keywords: ["status styles", "workflow"], component: StatusesPage },
  { id: "fields", group: "Workspace", title: "Custom fields", icon: pageIcon(TextCursorInput), keywords: ["columns"], component: CustomFieldsPage },
  {
    id: "behavior",
    group: "Workspace",
    title: "Behavior",
    icon: pageIcon(SlidersHorizontal),
    rows: [
      { id: "read-after", title: "Count an issue as read after", keywords: ["unread", "seen"] },
      { id: "open-in", title: "Open issues in", keywords: ["preview", "click"] },
      { id: "bookmark-for", title: "Bookmark for", keywords: ["pin", "duration"] },
      { id: "meMode", title: "Me Mode", keywords: ["only my issues"] },
      { id: "me-fields", title: "Fields", keywords: ["me mode", "user field"] },
    ],
    component: BehaviorPage,
  },
  { id: "notifications", group: "Workspace", title: "Notifications", icon: pageIcon(Bell), keywords: ["alerts", "unread", "inbox"], rows: NOTIFICATION_ROWS, component: NotificationsPage },
  {
    id: "appearance",
    group: "System",
    title: "Appearance",
    icon: pageIcon(Palette),
    keywords: ["look"],
    rows: [
      { id: "mode", title: "Mode", keywords: ["dark", "light", "automatic"] },
      { id: "accent", title: "Accent color", keywords: ["color", "highlight"] },
    ],
    component: AppearancePage,
  },
  {
    id: "shortcuts",
    group: "System",
    title: "Shortcuts",
    icon: pageIcon(Keyboard),
    keywords: ["keys", "keyboard"],
    get rows() {
      return shortcutRows(listPageCommands(), menuKeys);
    },
    component: ShortcutsPage,
  },
  { id: "status", group: "System", title: "Status", icon: pageIcon(Activity), keywords: ["diagnostics"], rows: STATUS_GROUPS, component: StatusPage },
  {
    id: "about",
    group: "System",
    title: "About",
    icon: pageIcon(Info),
    rows: [
      { id: "about-version", title: "Version" },
      { id: "about-data", title: "Data", keywords: ["data folder"] },
      { id: "about-logs", title: "Logs", keywords: ["log folder", "bug report"] },
    ],
    component: AboutPage,
  },
];

/** The pages without the menu's keys: for their list and ids, which don't depend on them. */
export const SETTINGS_PAGES = settingsPages([]);
