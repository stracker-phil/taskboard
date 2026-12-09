# Data

Where Taskboard keeps what, and the rules for changing it. Decision:
[ADR 0019](adr/0019-two-sqlite-files-through-rusqlite.md).

## Files

All in the config dir (`~/Library/Application Support/com.philippstracker.taskboard/`, debug `….debug/`),
0600 in a 0700 folder:

| File | Holds | Reset cache |
|---|---|---|
| `local.sqlite` | The owner's setup: Spaces, filter lists, views, bookmarks (`pin`), status style overrides, read and unread marks (`issue_seen`), last views and interactions (`issue_activity`) | kept |
| `cache` (in memory) | The tracker mirror (Jira today): spaces, issues, comments, people, versions, fields, change log, sync state, search index. An in-memory database, never a file ([ADR 0066](adr/0066-jira-data-lives-in-memory-only.md)); a `cache.sqlite` an earlier version left is deleted at launch | emptied; gone at every quit |
| `settings.json`, `keybindings.json`, `ui_state.json`, `modes.json`, `places.json` | Settings, key overrides, window layout (the hidden sidebar, the activity column's width), the app-wide modes Rust applies to every view (`store/modes.rs`: Me mode in all views, the bookmarks bar; an old file's `unreadOnly` is ignored, [ADR 0059](adr/0059-the-inbox-lists-unread-issues.md)), each view's remembered place (`store/`; no longer the Me chip or the text filter, [ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md): an old `onlyMine` seeds `view.only_mine` once at startup, `text` is ignored) | kept |
| `nav.json` | The main window's place: the open level and view, the open tabs and the active one, the last closed tabs' places, each level's last view, the expanded Spaces (`nav/`, `nav/tabs.rs`; a file without tabs is one tab); per tab the issue its Issue view shows and its Back and Forward steps, 100 each way (`nav/history.rs`, ADR 0052). A place that no longer exists falls back to the level's default view, then to Everything. Deleting a list or view drops what this file and `places.json` kept for it and the lists and views under it (`nav/forget.rs`), since ids are reused | kept |

Attachments shown in Quick Look are downloaded to `~/Library/Caches/<bundle identifier>/attachments/<id>/<name>`
(`issues::preview`, [ADR 0035](adr/0035-attachments-preview-in-quick-look.md)); the folder is removed when the app
starts and quits, and a file already there with the size Jira lists is reused. The folders are 0700, each file 0600 and
marked as downloaded from the internet (`com.apple.quarantine`, as Download and Save As… do).

The Jira token is in the Keychain only, never in a file or a log.

## Settings (`settings.json`)

`store/settings/`; missing keys read as defaults, values out of bounds are clamped on load.

| Section | Holds | Changed by |
|---|---|---|
| `connection` | site URL (normalized), email, token kind, token expiry date, cloud id, and what Test Connection found: account id, display name, time zone. Never the token (Keychain, service `Taskboard`, account = email) | `connection_save`, `connection_test` |
| `behaviour` | the read delay, the default bookmark duration, what a click opens, `allowJiraChanges` (Settings → Connection → Changes; off by default, [writes.md](writes.md)) | `behaviour_set` |
| `sync` | scope override (JQL or none), delta interval in front (1–60 min) and in the background (5–120 min), days to keep done issues (7–365), issue types left out (`excludedTypes`) | `scope_save`, `sync_save` |
| `notifications` | Settings → Notifications: which issues (`scope`, `involvement`, `excludedTypes`) and the events per channel (`inApp`, `mac`); replaces `behaviour.notifyAbout`, which an old file's load carries over once ([notifications.md](notifications.md)) | `notifications_save` |

Every section changes only through its own commands, which validate it; no command replaces the settings as a whole. Tracking a project writes `local.space`, not the settings.

## Access (`src-tauri/src/db/`)

- `Db::open(dir)` creates or migrates `local.sqlite`, deletes a leftover `cache.sqlite`, starts an empty mirror and
  opens one writer and two readers. Each connection opens `local.sqlite` and attaches the cache as `cache`, so
  cache tables are written `cache.issue`. The cache (`connection::Cache`) is a memdb database shared by name and
  held open by a keeper connection.
- `Db::read(|conn| …)` runs a query on a reader; `Db::write(|tx, changes| …)` is the only way to change data,
  in a transaction that begins immediate (as the migrations do), so a write that reads first never fails on the lock upgrade.
  The closure records what it changed (`changes.issue_changed(id)`, `changes.detail_changed(id)` when only the
  issue's detail changed, `changes.local_changed(LocalPart::Views)`); after the commit the app emits
  `issues_changed { ids, all }`, `issue_details_changed { ids }` and `local_changed { parts }`. A failed write
  rolls back and emits nothing. Writes in a burst (a sync's pages) are merged (`db::coalesce`): the first is
  announced at once, the rest at most every `ANNOUNCE_EVERY` (500 ms), the last one always.
- The page refetches by event (`src/queries/useEvents.ts`): `issues_changed` for named issues refreshes the
  rows, the sidebar, the bookmarks, the counts and those issues' detail; with `all` everything an issue shows
  up in; `issue_details_changed` only those issues' detail (one key per issue). `useEvents` hands the keys of its
  `INVALIDATIONS` table to @burrow/ui's `invalidate` (`@burrow/ui/query`), which never restarts a read already
  running but reads once more after it, so the last event of a sync is never lost to it; while the window is hidden
  it only marks the queries stale, and `catchUpOnShow` reads them when it shows again (both windows). The client is
  @burrow/ui's `createQueryClient` (`queries/queryClient.ts`): every failed read shows as an error toast,
  "<`meta.failure`>: <reason>", unless the query is `meta: { quiet: true }` because the page shows the failure or
  falls back on its own (the issue, its activity and whom it may mention: `IssueMissing`; Settings → Status; the
  palette search; avatars' initials; the empty view's match count; the double-click interval). The page's timers (Bookmarks' time left, a pull request's next status, the status bar's "2 min ago") also stop while
  it is hidden and catch up when it shows (@burrow/ui's `useDocumentVisible`).
- Every connection keeps a 16 MB page cache for the local file and 32 MB for the mirror, memory-maps up to 256 MB per
  file and keeps sorts and temporary tables in memory (`connection::tune`, `attach_cache`).
- `Db::reset_cache` detaches the cache everywhere, creates an empty one and emits `issues_changed { all: true }`.
- Upkeep (`db/upkeep.rs`): `Db::optimize` (`PRAGMA optimize`) runs at quit and after every full sync; Settings →
  Status shows the mirror's size in memory (`Db::cache_bytes`).
- Nothing a person wrote in Jira reaches a file ([`no-issue-data-on-disk.md`](../.claude/rules/no-issue-data-on-disk.md)):
  `local.sqlite` holds ids, keys, timestamps and the owner's own setup.

## Tables

**cache** (the tracker's data, plus our derived columns). `space`, `issue`, `comment`, `remote_link` and `issue_history` carry `source` (`jira`
today; migration `cache/0003`, [ADR 0029](adr/0029-issues-come-from-a-source-jira-is-the-first.md)); ids are
unique across sources (Jira's numeric ids; another source prefixes its own):

| Table | Notes |
|---|---|
| `space` | the tracker's projects (renamed from `project` in `cache/0003`): `id, key, name, avatar_url, raw, source`; the owner's Space settings are in `local.space`, so queries name this one `cache.space` |
| `status` | `id, name, category` (`new`, `indeterminate`, `done`) |
| `issue` | keyed by the numeric Jira id (as text), never the key. Normalized columns for everything the UI filters, groups or sorts on; `custom` (migration `cache/0011`, [ADR 0041](adr/0041-an-issues-big-texts-live-beside-its-row.md)): the non-null custom fields' values as one JSON object, which custom columns and custom-field filters read. Ours, derived during sync: `status_category`, `type_is_subtask`, `is_epic`, `sprint_id`, `sprint_state`, `comment_count`, `comments_synced_at`, `links_synced_at`, `history_synced_at`, `synced_at`, `gone`, `left_scope_at` (migration `cache/0012`: when reconciliation last found it outside the sync scope, [sync.md](sync.md#jobs)). Indexed by key ignoring case (`issue_key`) and by the number after its dash (`issue_key_number`) |
| `issue_body` | an issue's big texts, kept out of the rows every view reads (migration `cache/0011`, cascades): `description_html`, `description_adf`, and `raw`: the rest of Jira's issue JSON that no column or table holds (`sync::raw::kept_raw`: no description, custom fields or comment bodies, only the custom rendered fields). Attachments and links are read from `raw` (migration `cache/0009` clears the delta cursor so the next sync is a full one that fills the attachments) |
| `issue_change` | what the sync saw change (status, assignee, due date, priority, comments, created, gone), `updated` (a project's first sync in a fresh cache: the issue was updated after `issue_seen.seen_at`; no values, left out of the activity), and `mention`: one row per account a comment the cache hadn't seen mentions (`old_value` the comment id, `new_value` the account, `changed_at` the comment's time; `sync::mentions`). The inbox says "Mentioned you" only for the connected account's; the activity leaves them out. `people` (`sync::diff::people_added`): the connected account newly named in a people field (an opted-in user-type custom field, [notifications.md](notifications.md#people-fields)) by a newer version of the issue; `old_value` the field id, `new_value` the account id; a removal records nothing. The inbox says "Added you as <field name>"; the activity shows the field, by name, set to the account. `quiet` (migration `cache/0016`): 1 when the change doesn't count in app (Settings → Notifications, `notify::rules::settle`), so it never makes its issue unread; `NULL` not decided yet, counts. `author_id` (migration `cache/0017`): the account that made the change, `NULL` unknown, which counts ([notifications.md](notifications.md#authors)). Reconciliation deletes the changes older than `sync.keepHistoryDays` (90 by default) that the owner has seen (`changed_at` at or before `issue_seen.seen_at`), except `created` (the activity always shows it) and `gone` (the purge of gone issues counts from it); the rest go with their issue |
| `comment` | `body_html` from Jira, `body_text` (ours) for search, `body_adf` (migration `cache/0010`, [ADR 0036](adr/0036-rich-text-renders-from-adf-not-renderedfields.md)): the body as ADF, which the page is shown from (`adf::html_or`); null on rows from before the migration until the next sync, which then show `body_html` |
| `remote_link` | an issue's web links (migration `cache/0004`): `issue_id` (cascades), `id`, `position`, `url` (untrusted), `title`, `application`, `relationship`, `source`; replaced as a whole when the issue is opened, at most every 5 minutes: `issue.links_synced_at` (migration `cache/0005`) holds the last fetch (`issues::issue_sync_web_links`, `issues::fetched::FRESH_FOR`) |
| `issue_history` | an issue's history, Jira's changelog (migration `cache/0007`, [ADR 0031](adr/0031-issue-history-comes-from-the-changelog-on-demand.md)): `issue_id` (cascades), `position` (oldest first), `field` (Jira's name: `status`, `Fix Version`, `Sprint`), `field_id`, `from_value`/`to_value` (ids: status, account, version), `from_text`/`to_text`, `author_id`, `changed_at` (UTC, sorts with `issue_change`), `source`; replaced as a whole when the issue is opened, at most every 5 minutes: `issue.history_synced_at` holds the last fetch (`issues::issue_sync_history`). Never read by `changes::UNSEEN` |
| `pending_write` | a change sent to Jira and not settled yet (migration `cache/0014`, [writes.md](writes.md)): `issue_id` (cascades), `field` (`assignee`, `status`, `priority` or `title`; `writes::Field`), `value` (what was sent), `base` (what Jira last had, put back when the write fails), `created_at`. While a row exists the sync keeps `value` over what it fetches |
| `user` | people: `account_id`, `name`, `avatar_url`: the 48 px picture's address from Jira's user objects (assignee, reporter, comment and history authors), stored only when it is on Atlassian's avatar host (`net::AvatarUrl`, [ADR 0032](adr/0032-avatars-come-from-atlassians-avatar-host-through-rust.md)); `account_type` (migration `cache/0017`): Jira's `accountType` (`atlassian`, `app` for an automation, `customer`), `NULL` unknown; an answer without it keeps the known one (`sync::users::upsert_user`) |
| `avatar` | people's profile pictures (migration `cache/0008`, `avatars/`): `account_id`, `url` (the address last asked for), `mime`, `bytes` (the last picture that arrived, kept while a newer one fails), `fetched_at`, `failed_at`. Asked again after `avatars::FRESH_FOR` (7 days) or when `user.avatar_url` changed; not within `avatars::RETRY_AFTER` (1 day) of a failure |
| `version`, `field` | releases, custom field names and types (`type`, and `items` for a list field since `cache/0016`; the Columns popover and the filter editor offer the fields opted in or in use, `filter::RELEVANT_FIELD`; `cache/0015` dropped the sampled `used` and our `shown`) |
| `sync_state` | one row per sync scope, or per project for the full sync's cursor |
| `issue_fts` | FTS5 over key, summary, description and comments; rowid = the issue id; keeps its text for snippets; `remove_diacritics 2`. Queried by the palette and the `text` filter field, always through `search::match_expression` (quoted prefix terms, so typed FTS5 syntax stays literal) |

**local** (the owner's):

| Table | Notes |
|---|---|
| `space` | a tracked project as the sidebar shows it: name, icon, color (`1`–`12`), client, position, `default_columns` for new views; its Space settings (`local/0007`): `layouts` (JSON array of the layouts its views offer; null = all), `default_layout` and `default_group` for new views |
| `filter_list` | WHICH issues: the sidebar tree (`kind` everything, space, list, recent, pinned, viewed); a JSON filter ANDed with its ancestors |
| `view` | HOW to show a list: one tab; layout, columns, grouping, sort; `filter` (`local/0012`): its own conditions, ANDed with its list's ([ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)); `subtasks` (`local/0013`): how subtasks show ([ADR 0040](adr/0040-subtasks-are-the-children-of-a-views-results.md)); `only_mine` (`local/0014`): the saved Me chip ([ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)); `person` (`local/0020`): the saved person chip |
| `pin` | bookmarked issues, comments, filter lists and views (Bookmarks in the UI; `target_kind` `issue`, `comment`, `filter_list`, `view`), with an optional reason and expiry, an own `title` and the owner's order (`position`, `local/0019`; a new one goes last); active while not removed and not expired (`pins::active`); ended bookmarks stay in Recently removed for 7 days |
| `write_log` | every change sent to Jira with Jira's refusal, if any, for 180 days (`writes::sent`, `local/0021`, [writes.md](writes.md#record-of-changes)) |
| `status_style` | the owner's style of a status in every Space (`local/0026`, [ADR 0055](adr/0055-status-styles-are-chosen-app-wide-a-space-overrides.md)); no row = detected |
| `space_status_style` | overrides the app-wide style of a status in one Space (`local/0007`; `local/0026` lifted the choices every Space agreed on to `status_style`) |
| `field_choice` | where a custom field shows in every Space (`local/0027`, `field_choice`): `in_list` (a column and filter choice), `in_detail` (the Issue view); no row = hidden everywhere. Filled once from what the Spaces whose fields the owner set up showed, plus the fields in use (`db/field_seed.rs`, corrected by `local/0028`); a filter on a field ticks `in_list`; a field not downloaded yet starts a full sync when picked, and one no longer downloaded loses its cached values (`field_choice/forget.rs`: `issue.custom`, the rendered text in `issue_body.raw`) |
| `space_field` | where one Space hides a field opted in app-wide: `hiddenInList`, `hiddenInDetail` or `hidden`; no row = as app-wide (`space_config`) |
| `space_member` | the owner's choice who is on a Space's team (`active` 0/1); no row = the default: on for anyone ever assigned one of its issues, off for everyone else (`team`, `local/0017`, which replaced `space_member_off`). The team is also who the comment box offers for @mentions (`writes::mentionable`, [ADR 0064](adr/0064-comment-mentions-come-from-the-space-team.md)) |
| `issue_seen` | when the owner last looked at an issue: changes after it are unseen (`changes::UNSEEN`); the owner's own writes and changes move it up to the issue's `updated`; `unread`: marked unread by the owner, unread until read again. In the local file since `local/0015`, so a cache reset keeps it (`db::connection::carry_over_seen` copied the cache's rows once); no foreign key to `cache.issue`, `sync::store::forget_issue` deletes the row with its issue |
| `issue_activity` | (`local/0024`, `activity`) `viewed_at`: when the owner last opened the issue in the Issue view (`issue_viewed`); `interacted_at`: when they last viewed it, previewed it for the read delay (`issue_previewed`), bookmarked it or unbookmarked it (`pins::store`), or Jira took a change sent from the app (`writes::sent::record`). Both UTC text, null until it happens; a stamp announces `local_changed` with `activity`, which refreshes only rows and counts. No foreign key; `forget_issue` deletes the row with its issue |

Project ids in `local` point into `cache`; SQLite can't enforce that across files, so code cleans up.

## Filter lists and views

A filter (`filter::Filter`, [ADR 0024](adr/0024-filters-run-locally-in-sql.md)) is stored as
JSON; no condition is stored as null:

```json
{ "conditions": [
  { "field": "status", "op": "is", "value": "10003" },
  { "field": "customfield_10071", "op": "is", "value": "me" },
  { "field": "updated", "op": "withinLastDays", "value": 7 }
] }
```

- `field`: `status` (id), `statusCategory` (`new`, `indeterminate`, `done`; the category of the status type the
  owner picked in the issue's Space, else app-wide, else Jira's: `filter::STATUS_CATEGORY`), `type` (name), `assignee`,
  `reporter` (account id or `me`), `priority` (name), `epic` (the parent's issue id), `issueKey` and `parentKey`
  (issue keys, the issue's own or its parent's; `filter::parse_keys` checks and uppercases them, and `not in`
  keeps issues without a parent), `release` (fix version id),
  `sprint` (`active`, `future`, `closed` or a sprint id), `labels`, `due`, `updated`, `created`, `lastView`,
  `lastInteraction` (`issue_activity`), `project` (id),
  or a custom field id (Jira schema types user, option, string, number, date, datetime, array).
- `op`: `is`, `isNot`, `in`, `notIn`, `isEmpty`, `isNotEmpty`, `contains` (labels and text fields), `before`,
  `after` (`YYYY-MM-DD`), `withinLastDays`, `withinNextDays` (a number of days; dates are days in the account's
  time zone), `withinLastHours` (a number of hours back from now; times only: `updated`, `created`, `lastView`,
  `lastInteraction`).
- `value`: a string, a list of strings or a number of days, as the operator needs.

A view holds the same JSON in `view.filter` (migration `local/0012`, [ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)):
its own conditions, ANDed with its level's chain, so two views of one list can show different issues. Only the
view's issues are narrowed (`view_rows`, `view_board`, their groups and Board columns); the sidebar counts stay with the level. A view filter that can't be read or compiled is an error of that view only.
`view_set_filter(id, filter)` compiles it under the level first and puts its custom fields in the list (`field_choice`);
`list_conditions(id, viewId)` returns the view's conditions next to the level's (`ListConditions.view`,
`viewError`), and `View.ownConditions` counts them for the Filter badge. Duplicating a view or a filter list
copies the view filters, `view.only_mine` (`View.onlyMine`, set by `view_set_only_mine`) and `view.person`
(`View.person`, set by `view_set_person`).

The page edits both layers and the Me chip as drafts ([ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)):
`Narrowing.listDraft` and `Narrowing.viewDraft` stand in for the filter list's own and the view's stored conditions in
`view_rows` and `view_board` (a list draft only on a filter list), compiled under the same chain as the setters check
them, and nothing is written until Save View calls `list_set_filter`, `view_set_filter` and `view_set_only_mine`.
`list_match_count` counts the issues a level's chain and a draft match (with `me` only the connected account's, like
a view's `Narrowing.me`), for the empty level's reason. The popover shows the view's own `total`; the sidebar counts
each list's chain, every status ([ADR 0067](adr/0067-every-count-is-what-its-list-shows.md)).

Built in (migration `local/0002`): Everything (one "All issues" view grouped by Space), and under Home
Bookmarks (kind `pinned`; renamed by `local/0008`). The Unread list (kind `recent`) is gone since `local/0018`,
with its views and bookmarks; the inbox lists the unread issues ([ADR 0059](adr/0059-the-inbox-lists-unread-issues.md)).
Recently viewed (kind `viewed`, `local/0025`, position -1 so it leads Home) holds one condition, `lastView`
`withinLastHours` 24, which only `lists::list_set_window` changes (`withinLastHours` or `withinLastDays`, a count
of at least 1); `list_conditions` reports it as `fixed`. Its "All issues" view is ungrouped, sorted by last view
newest first, subtasks hidden (so a viewed subtask is a row but an unviewed child of a viewed issue isn't), with the columns Last view, Assignee, Status, Priority. Tracking a project (`lists::ensure_space`) adds its Space node with three views (All issues,
Board, Table; grouped by status; the Space's default columns, else Assignee, Epic, Release, Priority) and the
filter lists Current sprint, Epics, Release *next unreleased version* (when the project has one), Open bugs, each
with one List view. Positions among siblings stay 0, 1, 2, … (`order.rs`). Deleting a filter list deletes its
views and bookmarks; a level keeps at least one view.

### Group and sort keys

`view_rows(listId, viewId, narrowing)` returns the view's issues as `ViewData { groupBy, subtasks, groups,
rows, columns, total }` (`total`: the rows it holds, subtasks included; `view_board`'s `BoardData` has its cards'): the level's filter, plus the view's own conditions, plus the kind's own rule (Bookmarks: the actively bookmarked issues), plus the narrowing (`me`: the view's Me chip as drafted or saved, `text` in the key or summary ignoring
case and accents, `epic`, and the draft conditions `listDraft` and `viewDraft`).

A view's subtasks are the descendants of its results through `cache.issue.parent_id`, of any type
([ADR 0040](adr/0040-subtasks-are-the-children-of-a-views-results.md); `type_is_subtask` plays no part), down to
`views::subtasks::MAX_DEPTH` (5) levels, gone and untracked issues left out, fetched in one recursive CTE per
load (`subtasks::descendants`). They follow `view.subtasks` (migration `local/0013`, `view_set_subtasks`; null
reads `hidden`; duplicating copies it): `hidden` shows the results only; `list` adds every descendant as a row of
its own (`Row.isSubtask` when it isn't a result itself), grouped and sorted on its own values, with `me` and
`text` narrowing every row; `hierarchy` (`subtasks::nest`, `subtasks::expand`) groups the results that have no
ancestor among the results and puts each one's subtree right after it in depth order (`Row.depth`), unfiltered,
siblings sorted by the view's sort, with the group's count counting the roots and `me` and `text` narrowing the
roots only. Every row carries `childCount` (its direct children in the cache) and its `parentId`. `view_board`
always shows the results only. The sidebar counts the results. `places.json` keeps a view's collapsed rows
(`ViewPlace.collapsedParents`). Rows carry no read state; `issue_toggle_seen(id)` (the M key on a row) marks an
unread issue read and a read one unread.

| `groupBy` | Groups, in order |
|---|---|
| `status` | by style (In progress, In review, Blocked, To do, Backlog, Done), then name; Done starts collapsed |
| `statusType` | one group per style, in the same order |
| `project` | the Spaces in sidebar order |
| `client` | client labels A–Z, then Internal |
| `assignee` | me, the others A–Z, then Unassigned |
| `epic` | epics A–Z, then No epic |
| `release` | the first fix version, by release date, then No release |
| `sprint` | the active sprint, future sprints oldest first, closed sprints newest first (they start collapsed), then No sprint; an issue in several sprints counts under the one the Sprint column shows |
| `priority` | Highest to Lowest, then No priority |
| `due` | Overdue, Today, This week (to Sunday), Later, No due date |
| `none` | one group, no header |

`sort.by`: `updated`, `created`, `priority` (highest first when descending), `key` (by number within a
project), `due`, `summary`, `status`, `lastView`, `lastInteraction`; empty priorities, due dates, last views and
last interactions sort last either way; ties keep the
issue id order. Columns are standard ids (`statusType`, `assignee`, `reporter`, `epic`, `release`, `priority`, `labels`, `sprint`,
`due`, `lastView`, `lastInteraction`: the time today, "Yesterday", else the day) or a Jira custom field id (`columns_catalogue` lists them; Jira's internal `any` fields and the sprint
field are left out). `view.widths` (migration `local/0003`) holds the Table layout's column widths by column id; `view.wrap_titles` (`local/0004`, default on) whether the List wraps long titles; `view.inline_labels` (`local/0011`, default on) whether labels show as tags after the title while the view has no Labels column; `view.open_with` (`local/0009`, `preview`, `full` or null for Settings → Behavior) what a click on an issue opens; `filter_list.icon` (`local/0006`) and `filter_list.color`, `view.icon`, `view.color` (`local/0010`) the tile look (`look.rs`: a letter, digit or emoji, or a line icon name, on tile color 1–12; no icon shows the folder or the layout's tile, no color the plain icon); `view.collapsed` (`local/0005`) a Board's collapsed or expanded columns by group key (a status id when grouped by status; the rest keep their default, Done collapsed). `view_board` returns one column per group of the view's `group_by`: by status (also for `none`) in the Board order (Backlog, To do, In progress, Blocked, In review, Done, then Jira's status order), by status type in that style order, otherwise the List's groups (`views::groups::group`) in their order. `read_view` and `list_views` fit a view to its Space (`space_config`): a layout the Space switched off shows as its default layout, `View.layouts` lists the offered ones, and columns of fields the Space hides from lists are left out; `columns_catalogue(list_id)` leaves them out too (outside the Spaces only fields every Space hides).
`status_style` holds the owner's app-wide style per status (`status_styles_all`, `status_style_set_app`), `space_status_style` a Space's override (`status_styles_list`, `status_style_set`); `status_style::Styles::of` resolves an issue's style as its own Space's choice, else the app's, else detected.

## Rules

- Timestamps are UTC ISO 8601; the UI shows local time.
- Migrations are numbered SQL files in `src-tauri/migrations/<file>/`, listed in `db/migrate.rs`. Never edit
  a shipped one; add the next number. A file from a newer Taskboard is refused.
- Filters are evaluated in SQL on the cache, never sent to Jira as JQL; Jira is only queried by the sync.
