# Architecture

Taskboard is the owner's task and project manager for macOS: a local-first Jira Cloud client that mirrors
issues into a local SQLite cache and reads only from it; the few changes it makes go to Jira first ([writes.md](writes.md)). It is a Tauri 2 app: a Rust process owns every piece
of logic (Jira traffic, sync, storage, filtering, grouping), a React 19 webview renders state and forwards
intent. This page holds the rules every feature follows and grows with the code.

## Design rules

These rules hold everywhere in the code. Keep them when you change things.

1. **Rust owns the logic; React only renders** ([ADR 0001](adr/0001-rust-owns-the-logic.md)). Validation,
   ordering, filtering, grouping, dates and the CLI are Rust. The page asks, renders and forwards intent. Days are
   Rust's too: the page formats times with `Intl` and tells today from yesterday only by the boundaries `local_days`
   reports (`lib/time.ts` `dayOf`, [ADR 0074](adr/0074-the-owners-days-come-from-rust.md)).
2. **IPC only in `api.ts` files** ([ADR 0002](adr/0002-ipc-in-api-files.md)). Only `src/api/index.ts` (and
   `src/<module>/api.ts`) imports `@tauri-apps/*`. Everything else imports the `api` object, which is also
   what UI tests mock. `src/test/boundary.test.ts` enforces it.
3. **Errors are data** ([ADR 0003](adr/0003-errors-as-kinds.md)). Every command returns
   `Result<T, AppError>`, serialized as `{ kind, message, field? }`. The UI branches on `kind` only.
4. **Types are generated** ([ADR 0004](adr/0004-generated-ipc-types.md)). Every type crossing IPC derives
   `ts_rs::TS` and exports to `src/api/types.gen.ts` (camelCase). Never edit the generated file.
5. **Panics unwind** ([ADR 0005](adr/0005-panic-unwind.md)). A bug fails one command, not the app. Locks
   are taken with the poison-tolerant helpers in `lock.rs` (Burrow's `lock`).
6. **No color literal outside `src/styles/palettes/`** ([ADR 0007](adr/0007-color-palettes.md),
   [ADR 0073](adr/0073-the-accent-follows-the-family-system-or-nine-hues.md)). A Vitest scan enforces it.
7. **The look is native and light** ([ADR 0017](adr/0017-the-main-window-follows-the-taskboard-mockup.md), [ux.md](ux.md)).
8. **One write path into the data.** Every change goes through the data layer's one write function, which
   validates, saves and announces it as an event. No other code writes the data. There is no undo: reversing a
   change to Jira is a second change ([writes.md](writes.md#outcome)).
9. **Commands live in Rust** ([ADR 0012](adr/0012-commands-live-in-rust.md)). Menus, shortcuts, the palette
   and the CLI run commands of one bus by id; links run only the ones that navigate or prefill
   (`.claude/rules/robustness.md` → Outside).
10. **Small feature modules** ([ADR 0014](adr/0014-small-feature-modules.md)): by feature, pure cores, ports
    only where a swap is real, files under ~400 lines.
11. **Debug is a separate app on demo data** ([ADR 0011](adr/0011-debug-build-is-a-separate-app-with-demo-data.md));
    nothing in the repo carries real data ([`demo-data.md`](../.claude/rules/demo-data.md)).
12. **Local first** ([ADR 0020](adr/0020-jira-site-and-atlassian-gateway-are-the-hosts.md)): offline by default, network only
    to listed hosts, tokens in the Keychain. `tests/no_network.rs` (Burrow's `no_network`) allows `reqwest` as the
    only declared network crate and `reqwest`, `hyper` and `rustls` as the resolved ones.
13. **Shared code comes from Burrow** ([ADR 0077](adr/0077-shared-code-comes-from-burrow.md)): `@burrow/ui`,
    `burrow-core` and `burrow-tauri` at a pinned tag; Taskboard keeps one thin wrapper where it adds its texts,
    log, store or `AppError`, never a copy. Among them: the main window's show, hide and page commands
    (`burrow_tauri::window::MainWindow`, wrapped in `window/mod.rs`), private files (`burrow_core::fs::write_new`
    for the Quick Look copy), the activity column's `Splitter` and `usePaneSize`,
    `revealIn` (Board, inbox), the Status page's `StatusGroup` types, the comment field's `MarkdownEditor`
    (`@burrow/ui/markdown`, CodeMirror), the usage log (`usage`) and `copyWithToast`.

## Process model

```
┌──────────── Taskboard.app ────────────────────────────────────────────────┐
│  Webview (React)                          Rust core (tokio runtime)       │
│  ┌──────────────────────┐   invoke   ┌─────────────────────────────────┐  │
│  │ components/          │ ─────────▶ │ #[tauri::command]s per feature  │  │
│  │ state/store.ts       │            │ bus/ (commands by id)           │  │
│  │ commands/ (keys)     │ ◀───────── │ AppState, store/, data layer    │  │
│  │ api/index.ts         │   events   └─────────────────────────────────┘  │
│  └──────────────────────┘                                                 │
│  Native menu ◀────────────────────────────────▶ Rust                      │
└───────────────────────────────────────────────┬───────────────────────────┘
                     Unix socket (ipc/)         │
  `taskboard …` (2nd process, CLI) ─────────────┘
  taskboard://… (deep link) → tauri-plugin-deep-link → links.rs → remote/ (docs/links.md)
```

- **One instance.** The first process holds `taskboard.lock` and binds `taskboard.sock` in the config dir; a
  second `taskboard …` sends its request over the socket and exits ([ADR 0008](adr/0008-cli-asks-the-running-app.md)).
  The mechanics are Burrow's `instance` and `ipc`: Burrow's `cli` turns the parsed command line (`cli::parse`) into a start or an exit code
  (`lib.rs` `run`), `app.rs` binds with the lock before the app is built, and `remote::Remote` is the `Handler`.
  A launch that can't take the lock at all fails instead of running beside the owner; one that finds the owner
  starting or quitting waits up to `ipc::TIMEOUT` (5 s). The socket serves at most 32 clients at once and drops
  the rest; a line that is no known message is answered with `ipc::unknown_request()` and logged by serde's
  error class only, never its text.
- **State opens once the log runs.** `app.rs` registers Burrow's `log::after_logging` right after the log
  plugin and opens `AppState` there, so a store that moves a broken file aside, or a database that fails, says
  so in the log; a failure ends the launch with "Taskboard can't start" on stderr.
- **Launch requests wait for the page.** `launch.rs` sends each `LaunchEvent` through Burrow's `PageLaunches`:
  held until the page's `launch` listener is in place and it calls `launch_listen`, then emitted to the main
  window in the order sent; later ones go straight through. A page that starts loading again (`on_page_load`
  in `app.rs`) holds them until its next `launch_listen`. `state/useAppEvents.ts` handles them one after the
  other through @burrow/ui's `useLaunchEvents`, so the request that started the app is never missed.
- **The window** is declared `visible: false` and shown by Rust, so `--hidden` never flashes it. Closing it
  hides it; the app keeps running (and syncing) until Quit, and the Dock icon brings it back
  ([ADR 0016](adr/0016-closing-the-window-keeps-the-app-running.md)). There is no tray, LaunchAgent or global
  shortcut.
- **The CLI**: `taskboard` starts or activates the app; `status [--json]`, `show`, `focus`, `hide`,
  `open <KEY>`, `spaces`, `filters`, `views`, `go` (`open` and `go` take `-n`/`--new-tab`), `current [--all]`, `me`, `layout`, `search`, `sync [--full]` and `quit` (debug builds also `dev drift` and `dev seed-synthetic <n>`) ask the running app (`cli/`, `remote/`). `show`, `focus`, `open` and `go` start it
  when it isn't running; the others exit 2 with "Taskboard isn't running".
- **Settings** is a window of its own ([ux.md](ux.md#settings)).

## Data

The config dir is `~/Library/Application Support/com.philippstracker.taskboard/` (debug:
`….taskboard.debug/`). Settings, key bindings and window layout are small JSON files there, each a
`JsonStore` over a `JsonFile` (`store/json_store.rs` and `store/json_file.rs` re-export Burrow's `json_store`,
`json_file` and `fs`; a `SaveError` becomes `AppError::Io`; `store/keybindings.rs` wraps Burrow's `KeybindingsStore`,
whose `KeyError` becomes `AppError::InvalidInput` or `Io`): files 0600 in a 0700 folder, written atomically; a
missing file loads as defaults, unknown keys stay unread in the file and a file that cannot be parsed is moved aside as
`<name>.<timestamp>.corrupt`. For `settings.json` (the Jira site and account) and `keybindings.json` (the
owner's keys), Settings → Status shows a "Settings" or "Shortcuts: Reset at launch" warning naming the kept copy
(`SettingsStore::moved_aside`, `KeybindingsStore::moved_aside` on Burrow's `loaded()`); the window-state
stores start over silently. A store saves a changed copy before it swaps it in; an unchanged value is not saved.

The usage log (`usage/` on Burrow's `usage`, the page's recorder from `@burrow/ui`, [ADR 0078](adr/0078-a-usage-log-records-what-the-owner-does.md)) appends
one JSON line per command, page kind, window, overlay and error kind to `<log dir>/usage/usage-YYYY-MM.jsonl`
from a writer thread; ids and kinds only, files older than 12 months go at launch, and Settings → Privacy & Data
switches it off.

Taskboard's data is two SQLite files ([data.md](data.md), [ADR 0019](adr/0019-two-sqlite-files-through-rusqlite.md)):
`local.sqlite` holds the owner's setup (Spaces, filter lists, views, bookmarks); the Jira mirror is an in-memory
database attached as `cache`, gone at every quit ([ADR 0066](adr/0066-jira-data-lives-in-memory-only.md)). Nothing a
person wrote in Jira is written to disk ([`no-issue-data-on-disk.md`](../.claude/rules/no-issue-data-on-disk.md)). Every change goes through `Db::write`, which emits `issues_changed`,
`issue_details_changed` or `local_changed` after the commit, at most every 500 ms during a burst. Refetch from Jira empties only the mirror and fetches it again.

Jira is reached only through `jira/gateway/` ([jira.md](jira.md)): one `JiraClient` per connection, whose
gateway sends only the operations on its allowlist, to the site and `api.atlassian.com` only
([ADR 0025](adr/0025-all-jira-traffic-goes-through-one-allowlisted-gateway.md)); its `AvatarClient` fetches
profile pictures from Atlassian's avatar host only, without credentials, for `avatars/`
([ADR 0032](adr/0032-avatars-come-from-atlassians-avatar-host-through-rust.md)). The API token stays in the Keychain (`secrets.rs`);
`connection::JiraAccess` builds the client from the saved connection and reuses it (and its HTTP connections)
while the site stays the same; saving the connection starts a new one. The debug build serves the demo site from
the fake Jira on loopback. The sync engine (`sync/`, [sync.md](sync.md)) is the one task that fetches issues;
it asks a `sync::source::Source` (`SyncContext::source`), and `sync/jira_source.rs` is the only implementation
and the only part of `sync/` that names the Jira client
([ADR 0029](adr/0029-issues-come-from-a-source-jira-is-the-first.md)).

Which issues a sidebar level holds is decided locally: `lists/` keeps the tree of Spaces and filter lists,
`filter/` compiles their conditions to SQL over the cache, and `views/` keeps the tabs that decide how issues
show and may narrow which ([ADR 0024](adr/0024-filters-run-locally-in-sql.md),
[ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md), [data.md](data.md)). The page's unsaved Me chip and
Filter conditions travel with each view query as drafts until Save View writes them
([ADR 0038](adr/0038-filter-changes-are-drafts-until-the-view-is-saved.md)).

## Repository map

Target layout; folders appear with the code that needs them.

```
src-tauri/
  src/main.rs lib.rs         entry; identity (IDENTIFIER, APP_NAME, LINK_SCHEME), argv, then app::start
  src/app.rs handlers.rs     Tauri builder (the log plugin, `AppState` opened after them, the navigation guard); every registered
                             command (the install list)
  src/commands.rs launch.rs  settings, key bindings, UI state, links, logs; launch events held for the page
                             (Burrow's `launch`)
  src/folders.rs             the log, usage and data folders shown in Finder (Burrow's `folders`), off the main thread
  src/instance.rs ipc/       socket handoff to the running app, instance lock (Burrow's `instance` and `ipc`, in
                             Taskboard's words); ipc/: the messages, `IpcError` and `TIMEOUT` (protocol.rs)
  src/cli/ remote/           the clap command line and its replies; the app's side of each request (remote/levels
                             names sidebar levels and views; remote/places lists and opens them;
                             remote/links follows a taskboard:// link that links.rs parsed)
  src/events.rs state.rs     every event name; AppState
  src/panic_log.rs           a panic's thread and place in the log, never its message
  src/error.rs lock.rs       AppError (+ ErrorKind, sent as Burrow's `error_json`); poison-tolerant lock helpers (Burrow's `lock`)
  src/time.rs text.rs        stored timestamps (UTC text with milliseconds); HTML as plain text for search
  src/usage/                 the usage log on Burrow's `usage`: its source, switch, page command, Show Usage Log (ADR 0078)
  src/store/                 JsonFile, JsonStore and keybindings (Burrow's), settings/, ui_state, modes (app-wide
                             Me, bookmarks bar), places (each view's place)
  src/bus/                   the command bus (Burrow's `bus`: app.rs `Bus`, `Command`, `spawn`, `run_command`;
                             commands.rs the app's registrations)
  src/db/                    the two SQLite files: open, migrate, read, the one write path
  migrations/local/ cache/   numbered SQL migrations per file
  src/net.rs secrets.rs      hosts, the avatar host rule (AvatarUrl), answer and error types, log redaction; the Keychain
  src/jira/                  Jira Cloud: site, client, limiter, retries, requests in flight, paging, endpoints, DTOs,
                             JQL; capability.rs: what the app does with Jira, named by every endpoint (Settings →
                             Connection)
  src/jira/gateway/          the one door to Jira: endpoint allowlist, validated values, guard, the HTTP client,
                             the avatar client (avatar.rs)
  src/connection/            the Jira connection: Keychain access, Test Connection, tracked projects, scope
  src/sync/                  the sync engine: one task, the full sync, Jira JSON to rows, change records; the
                             schedule restarts after a panic (Burrow's `task::supervise`)
  src/notify/                Settings → Notifications: which changes make issues unread (rules, people
                             fields) and the macOS notifications after a change sync
  src/writes/                changes to Jira (assignee, status, priority, title, comments, web links, several issues at
                             once, drops): shown at once, sent once, settled by fetching the issue again
  src/adf/                   Atlassian Document Format to HTML for descriptions, rich fields and comments (pure;
                             media.rs: attached images as placeholders the page fills; markdown/: ADF to Markdown;
                             from_markdown/: Markdown to ADF for comments, with mentions, ADR 0063)
  src/filter/                filter conditions: the model, SQL compiler, conditions in words
  src/lists/ views/          the sidebar tree with counts and defaults; the view tabs and the view query (filter,
                             group, sort, rows, columns; subtasks.rs the results' descendants per subtask mode;
                             views/read.rs reads the tabs fitted to their Space, validate.rs cleans names, columns
                             and widths, edit.rs changes, moves and deletes them);
                             order.rs keeps positions; look.rs the tiles' icon and color
  src/search/                full-text search: safe FTS5 queries, the palette's issues and lists, the text field
  src/pins/                  local pins (Bookmarks in the UI): durations to local midnights, the Bookmarks view, Add to Home
  src/inbox/                 the inbox: the unread issues' snapshot while it is open, its rows and the bell's count
  src/changes/               unseen (unread) changes: the Since-yesterday and inbox words, read and unread
  src/issues/                one issue: detail, custom fields, related issues, activity, comments, web links,
                             attachments (preview.rs: the downloaded copies for Quick Look; download.rs: copies to Downloads or a
                             saved place; inline_image.rs: images in
                             rich text as data URLs), history (fetched.rs: how often details are fetched), markdown/: the
                             issue as Markdown for the clipboard
  src/pull_requests/         an issue's pull requests with their GitHub state from `gh` (ADR 0061): github.rs names a
                             pull request by its address, status.rs sums up gh's answer, gh.rs runs gh, mod.rs keeps
                             statuses for FRESH_FOR
  src/quicklook.rs           macOS only: the Quick Look panel on one file (ADR 0035)
  src/status_style/          the six status styles (status types): detection, the owner's app-wide choice and a Space's override
  src/space_config/          a Space's own settings: offered layouts, new views' layout and grouping, field visibility
                             (types.rs the settings, read.rs what views and the Issue view read, edit.rs the changes)
  src/activity/              when the owner last viewed an issue and last did anything with it (Recently viewed)
  src/field_choice/          which custom fields show app-wide: list, Issue view or nowhere (ADR 0056)
  src/me_mode/               which issues are mine in Me mode: the assignee plus the owner's rules (ADR 0051)
  src/team/                  who is on which Space's team: its assignees by default, the owner's choices on top
  src/avatars/               people's profile pictures: freshness, the `cache.avatar` rows, `user_avatar` (data URLs)
  src/nav/                   where the main window is (level and view, its tabs, Back and Forward, nav.json); previous/next Space
  src/<feature>/             one folder per feature: types, pure logic, commands.rs, tests
  src/window/ menu/          the main and Settings windows (window/mod.rs on Burrow's `MainWindow`; window/settings.rs: Burrow's `settings_window`), the
                             native app menu on Burrow's `menu` (menu/keys.rs: the owner's keys on its items;
                             menu/items.rs: `menus`, the table for the
                             current place; bar.rs: plan and show through `MenuBar`; place.rs: the place it reads;
                             palette.rs: the plan's items for the palette; shortcuts.rs: its keys for Settings →
                             Shortcuts and resting them while a key is recorded)
  src/dev/                   debug builds only: window frame, background launch, eval (Burrow's `dev`, prefix
                             `TASKBOARD`); fake.rs the fake Jira's server
  src/diagnostics/           Settings → Status: what the connection, the sync and this Mac report
  src/test_support/          fixtures, fakes (cfg test, test-util); the demo Jira site and the fake Jira (also debug)
  tauri.conf.json tauri.debug.conf.json
src/
  main.tsx modules.ts App.tsx
  api/index.ts types.gen.ts types.ts   the only IPC; generated and hand-written types
  queries/                   TanStack Query hooks and the event → query-key map (ADR 0018) on @burrow/ui's query
                             helpers (`createQueryClient`, `invalidate`, `catchUpOnShow`)
  state/store.ts slices/     UI-only state (zustand); slices/narrowing.ts the views' drafts and text filters
  shell/                     the main window frame: sidebar (on @burrow/ui's Sidebar shell) and content panel;
                             statusBar/ the status bar (ADR 0060)
  shell/toolbar/             the view toolbar: Group menu, Columns popover, Subtasks menu, Filter popover, Me chip
                             and Me popover (useMeMode.ts),
                             text filter, Save View (useViewDraft.ts)
  views/list/ views/table/   the List and Table layouts over the view query's rows (views/board/ the Board)
  issue/                     the Issue view, the preview (Peek.tsx), activity, rich text (JiraHtml.tsx, InlineImage.tsx);
                             hoverPeek/ the ⌥ + hover Peek; find/ Find in this issue (CSS Custom Highlights)
  inbox/                     the bell and its inbox of unread issues (ADR 0059)
  writes/                    changes to Jira: the status, assignee and priority menus, the bulk bar, CommentBox and
                             mentions, EditableTitle, AddWebLink, dragging onto groups
  meMode/                    how a Me rule reads
  pins/ palette/             Bookmarks; the command palette on @burrow/ui's `Palette` (prefixes, ranking, the
                             menus' and the page's commands, the rows and their keys)
  commands/                  in-window keys (the scopes and commands on @burrow/ui's page commands and keys)
  components/ (issue/: rings, pills, chips, avatars; look/: tiles and the look editor)
                             AppWindow.tsx: @burrow/ui's `WindowRoot` with Taskboard's error reports, around both
                             windows; sheets, popovers, tooltips, toasts, confirmations, menus, pop-up buttons,
                             segmented controls and the appearance (`useAppearance`) come from @burrow/ui directly
  components/settings/       the Settings pages on @burrow/ui's Settings kit (`SettingsWindow`, blocks, commit fields,
                             `ShortcutsPage`, `AboutPage`, `DiagnosticsGroups`); pages.tsx the page list (`settingsPages`)
  windows/<name>/ lib/ styles/ test/
docs/                        this folder; adr/ holds the decision records; plan/ (gitignored) the steps
scripts/*.sh scripts/dev/    release, install, stop, signing, clean build; the dev loop
.claude/                     rules, agents, skills, settings
```

## Webview hardening

The webviews show company content (Jira's HTML), so they are locked down
([ADR 0049](adr/0049-hardened-runtime-strict-csp-and-no-navigation.md)):
- The CSP in `tauri.conf.json` allows only the bundled scripts; styles come from the bundle and from the comment
  editor's CodeMirror, which injects its own (`style-src 'self' 'unsafe-inline'`); Jira's HTML passes an allow-list
  without `<style>` (`lib/jiraHtml.ts`). Images from the app, `data:` and `inline-image:`, no frames, objects, forms or
  `<base>`.
- Burrow's `navigation::guard()` (a plugin on every webview, registered in `app.rs`) blocks any navigation away
  from the app's own pages; web links open in the browser through `open_url`.
- Jira's HTML is sanitized before it is shown (`src/lib/jiraHtml.ts`).

## Platform

The code base targets **macOS on Apple Silicon** only. The platform-specific parts are listed in
[adapting.md](adapting.md).
