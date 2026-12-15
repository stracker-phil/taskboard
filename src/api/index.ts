import { getName, getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { UsageEvent } from "@burrow/ui";
import type {
  ActivityItem,
  AppError,
  AppInfo,
  AppStatusRow,
  JiraActivity,
  Assignees,
  Accent,
  LocalDays,
  Appearance,
  Behaviour,
  MeMatch,
  Capability,
  CapabilityRow,
  ChangeNotAllowed,
  BoardData,
  Change,
  ConnectionInput,
  ConnectionTest,
  ConnectionView,
  Diagnostics,
  DropOutcome,
  DropTargets,
  ErrorKind,
  Inbox,
  EventName,
  EventPayloads,
  Filter,
  Op,
  GroupBy,
  FieldChoiceRow,
  Keybindings,
  LinkTarget,
  SavedSearch,
  BulkOutcome,
  BulkStatus,
  IssueChange,
  Priorities,
  Priority,
  Layout,
  MenuCommand,
  FilterOptions,
  IssueDetail,
  IssueOpening,
  ListConditions,
  Narrowing,
  Notifications,
  PeopleField,
  Nav,
  PaletteResults,
  PaletteScope,
  SpaceConfig,
  SpaceLayouts,
  Person,
  PinDuration,
  PinKind,
  Pins,
  ProjectRow,
  Related,
  ScopeView,
  Settings,
  Privacy,
  SidebarTree,
  Sort,
  SpaceUpdate,
  Column,
  StatusStyleRow,
  SubtaskMode,
  Style,
  SyncOverview,
  SyncSettings,
  TeamMatrix,
  UiState,
  Mode,
  Modes,
  UserField,
  MeRuleEdit,
  View,
  ViewData,
  ViewGroup,
  ViewPlace,
  TransitionOption,
  WebLink,
  WriteOutcome,
  IssuePullRequests,
  MenuShortcut,
} from "./types";

export * from "./types";

/** The app's IPC entry point (ADR 0002). Tests mock this module. */
export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  /** Returns the settings as Rust saved them. */
  getKeybindings: () => invoke<Keybindings>("get_keybindings"),
  setKeybindings: (bindings: Keybindings) => invoke<Keybindings>("set_keybindings", { bindings }),
  getUiState: () => invoke<UiState>("get_ui_state"),
  setUiState: (ui: UiState) => invoke<UiState>("set_ui_state", { ui }),
  /** Me mode in every view and where the bookmarks show (`modes.json`). */
  modesGet: () => invoke<Modes>("modes_get"),
  modeSet: (mode: Mode, on: boolean) => invoke<Modes>("mode_set", { mode, on }),
  openLogFolder: () => invoke<void>("open_log_folder"),
  /** Settings → Status: the connection, the sync and this Mac, each row with a tone and maybe a command. */
  diagnosticsGet: () => invoke<Diagnostics>("diagnostics_get"),
  /** https links only; Rust refuses anything else. */
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  doubleClickMs: () => invoke<number>("double_click_ms"),
  /** Downloads the attachment from the Jira site (once per app run) and shows it in Quick Look. */
  attachmentPreview: (issueId: string, attachmentId: string) => invoke<void>("attachment_preview", { issueId, attachmentId }),
  /** Saves the attachment to the Downloads folder under a free name and shows it in Finder. */
  attachmentDownload: (issueId: string, attachmentId: string) => invoke<void>("attachment_download", { issueId, attachmentId }),
  /** Asks where to save the attachment and saves it there; false when the owner cancels the panel. */
  attachmentSaveAs: (issueId: string, attachmentId: string) => invoke<boolean>("attachment_save_as", { issueId, attachmentId }),
  /** Where the webview loads an image attached to the issue for rich text; it fails to load when there is none (ADR 0042). */
  inlineImageUrl: (issueId: string, attachmentId: string) => `inline-image://localhost/${encodeURIComponent(issueId)}/${encodeURIComponent(attachmentId)}`,
  logError: (message: string) => invoke<void>("log_frontend_error", { message }),
  launchListen: () => invoke<void>("launch_listen"),
  /** Runs a command of the Rust command bus by id (`app:settings`, `view:toggleSidebar`, …); rejects when it is unknown, disabled or fails. */
  runCommand: (id: string) => invoke<void>("run_command", { id }),
  /** The saved connection, whether a token is in the Keychain and when it runs out; never the token. */
  connectionGet: () => invoke<ConnectionView>("connection_get"),
  /** `token` goes to the Keychain; `null` keeps the stored one. */
  connectionSave: (input: ConnectionInput, token: string | null) => invoke<ConnectionView>("connection_save", { input, token }),
  /** Tests the saved connection. Errors: `auth`, `offline`, `not_found` (the site gave no cloud id), `not_connected`. */
  connectionTest: () => invoke<ConnectionTest>("connection_test"),
  /** The projects fetched last time, with the owner's tracked flag. */
  projectsList: () => invoke<ProjectRow[]>("projects_list"),
  /** Fetches the projects from Jira, then lists them. */
  projectsRefresh: () => invoke<ProjectRow[]>("projects_refresh"),
  projectTrack: (projectId: string, tracked: boolean) => invoke<void>("project_track", { projectId, tracked }),
  scopeGet: () => invoke<ScopeView>("scope_get"),
  /** Rejects with `invalid_jql` and Jira's messages. */
  scopeValidate: (jql: string) => invoke<void>("scope_validate", { jql }),
  /** `null` goes back to the default scope; an invalid query rejects with `invalid_jql`. */
  scopeSave: (jql: string | null) => invoke<ScopeView>("scope_save", { jql }),
  /** Saves the intervals and days to keep; the scope changes through `scopeSave`. */
  syncSave: (sync: SyncSettings) => invoke<SyncSettings>("sync_save", { sync }),
  syncIssueTypes: () => invoke<string[]>("sync_issue_types"),
  /** Saves Settings → Notifications; Rust settles every recorded change again, so it applies to what is unread too. */
  notificationsSave: (notifications: Notifications) => invoke<Notifications>("notifications_save", { notifications }),
  /** The cached issues' types plus those left out, for the Notifications type picker. */
  notificationIssueTypes: () => invoke<string[]>("notification_issue_types"),
  /** The opted-in custom fields of a user type. */
  notificationPeopleFields: () => invoke<PeopleField[]>("notification_people_fields"),
  /** What Taskboard is asking Jira right now; `jira_activity` events follow every change. */
  jiraActivity: () => invoke<JiraActivity>("jira_activity"),
  /** The sync state and what the cache holds per tracked project. */
  syncOverview: () => invoke<SyncOverview>("sync_overview"),
  /** Queues a full sync and returns at once; progress arrives as `sync_progress` and `sync_state` events. */
  syncRun: () => invoke<void>("sync_run"),
  /** Deletes the Jira cache; Spaces, filter lists, views and pins stay. */
  cacheReset: () => invoke<void>("cache_reset"),
  /** Everything, Home and the tracked Spaces with their filter lists and open counts. */
  sidebarTree: () => invoke<SidebarTree>("sidebar_tree"),
  /** `parentId`: a Space's node, or Everything's for a list under Home. Resolves to the new list's id. */
  listCreate: (parentId: number, name: string, filter: Filter | null) => invoke<number>("list_create", { parentId, name, filter }),
  listRename: (id: number, name: string) => invoke<void>("list_rename", { id, name }),
  listDuplicate: (id: number) => invoke<number>("list_duplicate", { id }),
  /** Also deletes its views and the pins on it. */
  listDelete: (id: number) => invoke<void>("list_delete", { id }),
  listMove: (id: number, position: number) => invoke<void>("list_move", { id, position }),
  listSetFilter: (id: number, filter: Filter) => invoke<void>("list_set_filter", { id, filter }),
  /** Recently viewed's time window: the last `count` hours or days. */
  listSetWindow: (id: number, op: Op, count: number) => invoke<void>("list_set_window", { id, op, count }),
  /** What `id` inherits ANDed with `filter` in place of its own conditions. */
  /** A level's locked conditions (with display names), a filter list's own ones and the view's own ones. */
  listConditions: (id: number, viewId: number | null) => invoke<ListConditions>("list_conditions", { id, viewId }),
  /** The fields and cached values the Filter popover's selects offer. */
  filterOptions: (listId: number) => invoke<FilterOptions>("filter_options", { listId }),
  /** Typed issue keys as a key condition stores them; invalid input names a word that isn't a key. */
  filterParseKeys: (text: string) => invoke<string[]>("filter_parse_keys", { text }),
  /** `me`: only the connected account's issues, like the Me chip. */
  listMatchCount: (id: number, filter: Filter, me: boolean) => invoke<number>("list_match_count", { id, filter, me }),
  spaceMove: (projectId: string, position: number) => invoke<void>("space_move", { projectId, position }),
  spaceUpdate: (projectId: string, update: SpaceUpdate) => invoke<void>("space_update", { projectId, update }),
  spaceSetAccent: (projectId: string, accent: Accent | null) => invoke<void>("space_set_accent", { projectId, accent }),
  /** "Use as Space default": the columns new views in this Space start with. */
  spaceDefaultColumns: (projectId: string, columns: string[]) => invoke<void>("space_default_columns", { projectId, columns }),
  /** Where the main window is; Everything when the saved place is gone. */
  navCurrent: () => invoke<Nav>("nav_current"),
  /** Opens a level at `viewId`, or at its last or default view when `viewId` is null. */
  navGo: (listId: number, viewId: number | null) => invoke<Nav>("nav_go", { listId, viewId }),
  /** The active tab's preview shows `issue`, or none (`taskboard current`). */
  navSetPreview: (issue: string | null) => invoke<void>("nav_set_preview", { issue }),
  /** Opens a level (at `viewId`, else its last or default view) with `issue` in its Issue view, as one step Back
   *  returns from. */
  navOpenIssue: (listId: number, viewId: number | null, issue: string) => invoke<Nav>("nav_open_issue", { listId, viewId, issue }),
  /** A new tab at the level (at `viewId`, else its last or default view; the active tab's place without a level),
   *  switched to with `activate`. */
  navTabNew: (listId: number | null, viewId: number | null, activate: boolean) => invoke<Nav>("nav_tab_new", { listId, viewId, activate }),
  navTabActivate: (id: number) => invoke<Nav>("nav_tab_activate", { id }),
  navTabClose: (id: number) => invoke<Nav>("nav_tab_close", { id }),
  /** Moves the tab before `before`, or to the end. */
  navTabMove: (id: number, before: number | null) => invoke<Nav>("nav_tab_move", { id, before }),
  /** The Space nodes the owner expanded in the sidebar. */
  navSetExpanded: (expanded: number[]) => invoke<Nav>("nav_set_expanded", { expanded }),
  /** The active tab's Issue view shows `issue`, or none (its Back and Forward steps). */
  navSetIssue: (issue: string | null) => invoke<Nav>("nav_set_issue", { issue }),
  /** Back or forward in the active tab's history; `Nav.issue` is the issue to show there. */
  navBack: () => invoke<Nav>("nav_back"),
  navForward: () => invoke<Nav>("nav_forward"),
  /** A filter list's icon by name; null goes back to the folder. */
  /** No icon is the folder; no color shows the icon plain. */
  listSetLook: (id: number, icon: string | null, color: string | null) => invoke<void>("list_set_look", { id, icon, color }),
  viewsOf: (listId: number) => invoke<View[]>("views_of", { listId }),
  viewCreate: (listId: number, name: string, layout: Layout) => invoke<View>("view_create", { listId, name, layout }),
  viewRename: (id: number, name: string) => invoke<View>("view_rename", { id, name }),
  viewDuplicate: (id: number) => invoke<View>("view_duplicate", { id }),
  viewSetLayout: (id: number, layout: Layout) => invoke<View>("view_set_layout", { id, layout }),
  viewSetColumns: (id: number, columns: string[]) => invoke<View>("view_set_columns", { id, columns }),
  viewSetGroup: (id: number, groupBy: GroupBy) => invoke<View>("view_set_group", { id, groupBy }),
  viewSetSort: (id: number, sort: Sort) => invoke<View>("view_set_sort", { id, sort }),
  viewSetWrap: (id: number, wrap: boolean) => invoke<View>("view_set_wrap", { id, wrap }),
  /** Labels as tags after the title while the view has no Labels column. */
  viewSetInlineLabels: (id: number, inline: boolean) => invoke<View>("view_set_inline_labels", { id, inline }),
  /** How the view shows subtasks; the Board ignores it. */
  viewSetSubtasks: (id: number, mode: SubtaskMode) => invoke<View>("view_set_subtasks", { id, mode }),
  /** No icon shows the layout's; no color shows the icon plain. */
  viewSetLook: (id: number, icon: string | null, color: string | null) => invoke<View>("view_set_look", { id, icon, color }),
  /** Null follows Settings → General. */
  viewSetOpenWith: (id: number, openWith: IssueOpening | null) => invoke<View>("view_set_open_with", { id, openWith }),
  /** The Table layout's column widths by column id; Rust clamps them to 48–800. */
  viewSetWidths: (id: number, widths: Record<string, number>) => invoke<View>("view_set_widths", { id, widths }),
  viewMove: (id: number, position: number) => invoke<View[]>("view_move", { id, position }),
  /** Rejects with `invalid_input` for the last view of a level. */
  viewDelete: (id: number) => invoke<View[]>("view_delete", { id }),
  /** A view's issues, filtered by its level and `narrowing`, grouped and sorted by the view. */
  viewRows: (listId: number, viewId: number, narrowing: Narrowing) => invoke<ViewData>("view_rows", { listId, viewId, narrowing }),
  /** The Board layout: a column per status of the issues shown, with the cards' rows. */
  viewBoard: (listId: number, viewId: number, narrowing: Narrowing) => invoke<BoardData>("view_board", { listId, viewId, narrowing }),
  /** The view's own conditions, ANDed with its level's; rejects with `invalid_input` when they don't compile. */
  viewSetFilter: (id: number, filter: Filter) => invoke<View>("view_set_filter", { id, filter }),
  viewSetOnlyMine: (id: number, on: boolean) => invoke<View>("view_set_only_mine", { id, on }),
  /** Saves the person chip; null for anyone. */
  viewSetPerson: (id: number, person: string | null) => invoke<View>("view_set_person", { id, person }),
  viewSetMeRules: (id: number, rules: MeMatch[] | null) => invoke<View>("view_set_me_rules", { id, rules }),
  /** Whom the person chip offers: me, then the assignees of the view's issues before the chip narrows them. */
  viewPeople: (listId: number, viewId: number, narrowing: Narrowing) => invoke<Person[]>("view_people", { listId, viewId, narrowing }),
  viewSetColumnCollapsed: (id: number, statusId: string, collapsed: boolean) => invoke<View>("view_set_column_collapsed", { id, statusId, collapsed }),
  /** How long an open issue takes to count as seen, and the default pin duration. */
  behaviourSet: (behaviour: Behaviour) => invoke<Settings>("behaviour_set", { behaviour }),
  privacySet: (privacy: Privacy) => invoke<Settings>("privacy_set", { privacy }),
  usageRecord: (event: UsageEvent) => invoke<void>("usage_record", { event }),
  /** Light, dark or following macOS; every window repaints. */
  appearanceSet: (appearance: Appearance) => invoke<Settings>("appearance_set", { appearance }),
  accentSet: (accent: Accent) => invoke<Settings>("accent_set", { accent }),
  /** The owner's day boundaries and time zone, for "today" and "yesterday" (ADR 0074). */
  localDays: () => invoke<LocalDays>("local_days"),
  issueGet: (id: string) => invoke<IssueDetail>("issue_get", { id }),
  /** Remove from cache: only for an issue gone from Jira. */
  issueForget: (id: string) => invoke<void>("issue_forget", { id }),
  issueActivity: (id: string) => invoke<ActivityItem[]>("issue_activity", { id }),
  issueRelated: (id: string) => invoke<Related>("issue_related", { id }),
  /** The id of the issue Taskboard holds that a link in Jira text browses to on the site; null for any other link. */
  issueAtLink: (href: string) => invoke<string | null>("issue_at_link", { href }),
  /** The command palette's issues (by key and full text) and filter lists for the typed text; a scope searches one kind with room for more. */
  paletteQuery: (text: string, scope: PaletteScope = "all") => invoke<PaletteResults>("palette_query", { text, scope }),
  /** The filter lists that only search for text (the palette's saved searches). */
  savedSearches: () => invoke<SavedSearch[]>("saved_searches"),
  /** The palette's last searches, newest first; remembering or forgetting one answers the new list. */
  recentSearches: () => invoke<string[]>("recent_searches"),
  searchRemember: (text: string) => invoke<string[]>("search_remember", { text }),
  searchForget: (text: string) => invoke<string[]>("search_forget", { text }),
  /** Every enabled item of the app menu, in menu order, for the command palette. */
  menuCommands: () => invoke<MenuCommand[]>("menu_commands"),
  /** Every app menu item with a key, in menu order, for Settings → Shortcuts. */
  menuKeys: () => invoke<MenuShortcut[]>("menu_keys"),
  /** Rests the menu's keys while a shortcut is recorded, so a key the menu holds reaches the recorder. */
  pauseMenuKeys: (recording: boolean) => invoke<void>("pause_menu_keys", { recording }),
  issuesMarkSeen: (ids: string[]) => invoke<void>("issues_mark_seen", { ids }),
  /** The Issue view shows the issue: its last view and last interaction. */
  issueViewed: (id: string) => invoke<void>("issue_viewed", { id }),
  /** The preview stayed on the issue: its last interaction. */
  issuePreviewed: (id: string) => invoke<void>("issue_previewed", { id }),
  /** Unread again: from the activity item at `from` (its time) on, or the whole issue. */
  issueMarkUnread: (id: string, from: string | null = null) => invoke<void>("issue_mark_unread", { id, from }),
  /** Read when it is unread, else unread again. */
  issueToggleSeen: (id: string) => invoke<void>("issue_toggle_seen", { id }),
  /** Snapshots the unread issues and lists them; read ones stay listed until `inboxClose`. */
  inboxOpen: () => invoke<Inbox>("inbox_open"),
  /** The open inbox's issues with their read state now. */
  inboxRows: () => invoke<Inbox>("inbox_rows"),
  inboxClose: () => invoke<void>("inbox_close"),
  /** How many issues are unread: the bell's badge. */
  inboxCount: () => invoke<number>("inbox_count"),
  inboxMarkAllSeen: () => invoke<void>("inbox_mark_all_seen"),
  pinsList: () => invoke<Pins>("pins_list"),
  /** Pins the target, or changes the duration and reason of its pin. */
  pinCreate: (kind: PinKind, target: string, duration: PinDuration, reason: string | null) =>
    invoke<void>("pin_create", { kind, target, duration, reason }),
  /** Ends the pin now; it moves to Recently unpinned. */
  pinRemove: (id: number) => invoke<void>("pin_remove", { id }),
  /** The bookmark's own name; null or blank shows the item's name. */
  pinRename: (id: number, title: string | null) => invoke<void>("pin_rename", { id, title }),
  /** Moves the bookmark before another one, or last for null. */
  pinMove: (id: number, before: number | null) => invoke<void>("pin_move", { id, before }),
  /** P: unpins the issue, or pins it until unpinned. */
  pinToggleIssue: (id: string) => invoke<void>("pin_toggle_issue", { id }),
  /** Fetches the issue's comments from Jira when the cached ones may be behind. */
  issueSyncComments: (id: string) => invoke<boolean>("issue_sync_comments", { id }),
  /** The issue's cached web links (pull requests, documents). */
  issueWebLinks: (id: string) => invoke<WebLink[]>("issue_web_links", { id }),
  /** The issue as Markdown for the clipboard: front matter, description, rich fields, web links, comments. */
  issueMarkdown: (id: string) => invoke<string>("issue_markdown", { id }),
  /** Fetches the issue's web links from Jira; true when they changed. */
  issueSyncWebLinks: (id: string) => invoke<boolean>("issue_sync_web_links", { id }),
  /** The issue's pull requests with the GitHub statuses already known; runs nothing. */
  issuePullRequests: (id: string) => invoke<IssuePullRequests>("issue_pull_requests", { id }),
  /** Asks `gh` for the statuses that are due (older than 5 minutes), then answers like `issuePullRequests`. */
  issueSyncPullRequests: (id: string) => invoke<IssuePullRequests>("issue_sync_pull_requests", { id }),
  /** Fetches the issue's history (Jira's changelog) at most every 5 minutes; true when it changed. */
  issueSyncHistory: (id: string) => invoke<boolean>("issue_sync_history", { id }),
  /** Changes the issue in Jira; the cache shows it at once and takes the old value back when Jira refuses. */
  issueWrite: (id: string, change: Change) => invoke<WriteOutcome>("issue_write", { id, change }),
  /** Assigns the issue to me, or unassigns it when it is mine. */
  issueToggleMine: (id: string) => invoke<WriteOutcome>("issue_toggle_mine", { id }),
  /** Adds a plain-text comment in Jira; it shows in the activity at once. */
  /** What Taskboard does with Jira; the changes allowed or not. */
  jiraCapabilities: () => invoke<CapabilityRow[]>("jira_capabilities"),
  connectionChangePermissions: () => invoke<ChangeNotAllowed[]>("connection_change_permissions"),
  jiraCapabilitySet: (capability: Capability, enabled: boolean) => invoke<Settings>("jira_capability_set", { capability, enabled }),
  issueComment: (id: string, text: string) => invoke<WriteOutcome>("issue_comment", { id, text }),
  /** `title` null: named after its pull request or address. */
  /** Links the issue to the one with the typed key (“relates to”). */
  issueAddIssueLink: (id: string, key: string) => invoke<WriteOutcome>("issue_add_issue_link", { id, key }),
  issueAddWebLink: (id: string, url: string, title: string | null) => invoke<WriteOutcome>("issue_add_web_link", { id, url, title }),
  /** The groups of a view grouped this way that may take the dragged issue. */
  /** `groups`: the view's groups in its order; the issue comes from the group `fromKey`. */
  issueDropTargets: (id: string, groupBy: GroupBy, fromKey: string, groups: ViewGroup[]) =>
    invoke<DropTargets>("issue_drop_targets", { id, groupBy, fromKey, groups }),
  /** Moves the issue into a group of a view grouped this way (a drop). */
  issueDrop: (id: string, groupBy: GroupBy, key: string) => invoke<DropOutcome>("issue_drop", { id, groupBy, key }),
  /** The moves Jira offers from the issue's status. */
  issueTransitions: (id: string) => invoke<TransitionOption[]>("issue_transitions", { id }),
  issuePriorities: (id: string) => invoke<Priorities>("issue_priorities", { id }),
  /** For the picked issues: the statuses, priorities and people every one of them allows. */
  issuesBulkStatuses: (ids: string[]) => invoke<BulkStatus[]>("issues_bulk_statuses", { ids }),
  issuesBulkPriorities: (ids: string[]) => invoke<Priority[]>("issues_bulk_priorities", { ids }),
  issuesBulkAssignees: (ids: string[]) => invoke<Person[]>("issues_bulk_assignees", { ids }),
  /** Sends the changes one after another; `what` and `total` word the toast. */
  issuesWriteMany: (changes: IssueChange[], what: string, total: number) => invoke<BulkOutcome>("issues_write_many", { changes, what, total }),
  /** The person's profile picture as a `data:` URL, fetched and cached by Rust; null shows initials. */
  userAvatar: (accountId: string) => invoke<string | null>("user_avatar", { accountId }),
  placeGet: (listId: number, viewId: number) => invoke<ViewPlace | null>("place_get", { listId, viewId }),
  placeSet: (listId: number, viewId: number, place: ViewPlace) => invoke<void>("place_set", { listId, viewId, place }),
  /** The system clipboard; only text. */
  copyText: (text: string) => navigator.clipboard.writeText(text),
  /** The `taskboard://` link to an issue or a sidebar level. */
  appLink: (target: LinkTarget) => invoke<string>("app_link", { target }),
  /** Every column a view can show: the standard ones, then the site's custom fields. */
  columnsCatalogue: (listId: number) => invoke<Column[]>("columns_catalogue", { listId }),
  statusStylesList: (projectId: string) => invoke<StatusStyleRow[]>("status_styles_list", { projectId }),
  /** `style` null: back to the app-wide style. */
  statusStyleSet: (projectId: string, statusId: string, style: Style | null) =>
    invoke<StatusStyleRow[]>("status_style_set", { projectId, statusId, style }),
  /** Every status of the tracked projects with its app-wide style. */
  statusStylesAll: () => invoke<AppStatusRow[]>("status_styles_all"),
  /** `style` null: back to the detected style. */
  statusStyleSetApp: (statusId: string, style: Style | null) => invoke<AppStatusRow[]>("status_style_set_app", { statusId, style }),
  spaceConfig: (projectId: string) => invoke<SpaceConfig>("space_config", { projectId }),
  spaceSetLayouts: (projectId: string, layouts: SpaceLayouts) => invoke<SpaceConfig>("space_set_layouts", { projectId, layouts }),
  /** Where the Space shows a field opted in app-wide; it can't show one where the app doesn't. */
  spaceSetField: (projectId: string, fieldId: string, inList: boolean, inDetail: boolean) =>
    invoke<SpaceConfig>("space_set_field", { projectId, fieldId, inList, inDetail }),
  /** Every custom field of the site with where it shows app-wide. */
  fieldChoices: () => invoke<FieldChoiceRow[]>("field_choices"),
  /** Neither place hides the field everywhere, and the sync stops downloading it. */
  fieldChoiceSet: (fieldId: string, inList: boolean, inDetail: boolean) => invoke<FieldChoiceRow[]>("field_choice_set", { fieldId, inList, inDetail }),
  /** Reporter and the custom user fields Me mode may count (Settings → General → Me Mode). */
  meUserFields: () => invoke<UserField[]>("me_user_fields"),
  meRuleEdit: (edit: MeRuleEdit) => invoke<Settings>("me_rule_edit", { edit }),
  /** Who the issue may be assigned to: its Space's active team, me first, and who has it now. */
  issueAssignees: (id: string) => invoke<Assignees>("issue_assignees", { id }),
  /** Whom a comment on the issue may mention: its Space's team, without me. */
  issueMentionable: (id: string) => invoke<Person[]>("issue_mentionable", { id }),
  /** Every person with activity in a tracked Space against every Space (Settings → Team). */
  teamMatrix: () => invoke<TeamMatrix>("team_matrix"),
  spaceSetMember: (projectId: string, accountId: string, active: boolean) =>
    invoke<TeamMatrix>("space_set_member", { projectId, accountId, active }),
  appInfo: async (): Promise<AppInfo> => {
    const [name, version] = await Promise.all([getName(), getVersion()]);
    return { name, version };
  },
  listen: <E extends EventName>(event: E, handler: (payload: EventPayloads[E]) => void): Promise<UnlistenFn> =>
    listen<EventPayloads[E]>(event, (e) => handler(e.payload)),
};

/** Every `ErrorKind` Rust sends; the `Record` makes the compiler check the list is complete. */
const ERROR_KINDS: Record<ErrorKind, true> = {
  io: true,
  invalid_input: true,
  not_found: true,
  not_connected: true,
  db: true,
  auth: true,
  offline: true,
  invalid_jql: true,
  internal: true,
};

export function toAppError(e: unknown): AppError {
  if (!(e !== null && typeof e === "object" && "message" in e)) return { kind: "io", message: String(e) };
  if ("kind" in e && Object.hasOwn(ERROR_KINDS, String(e.kind))) return e as AppError;
  return { kind: "io", message: String(e.message) };
}
