# Taskboard

My task and project manager for macOS: a local-first Jira Cloud client. It mirrors my Jira issues
into a local SQLite cache and shows them in a fast, native-looking window with Spaces, filter lists and views,
so nothing waits on the network.

It is a local tool for one person on one Mac. Published as source, as-is: no releases, no binaries, no
support. To build it or port it, point a coding agent at [AGENTS.md](AGENTS.md).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screens/list-dark.png">
  <img alt="A Space's issues in the List layout, grouped by status, with subtasks under their parents" src="docs/screens/list-light.png">
</picture>

## What it does

- **A local mirror of Jira:** a full sync of the chosen projects, then quick change syncs; it works offline
  and shows what is cached. It changes Jira only when asked to, and only with "Allow changes to Jira" on.
- **Spaces, filter lists and views:** each tracked project is a Space with its own filter lists (current
  sprint, open bugs, a release); every list has views as tabs, shown as a List, a Board or a Table, grouped,
  sorted and with their own columns, filter, Me chip and subtasks (hidden, under their parent or as rows).
  Filters run locally, so they are instant; changes stay a draft until Save View (⌘S). Spaces, lists and views
  get their own icon and color. Places open in tabs (⇧⌘T, or ⌘-click), each with its own Back and Forward.
- **Settings for every Space or one:** status styles (six status types from Backlog to Done, which views can
  also group by) and the custom fields to download are chosen for all Spaces at once; a Space can override its
  statuses, leave out fields, and sets its layouts, how new views start and its team.
- **What changed:** the inbox under the bell in the top-right corner (⇧⌘U) lists the issues with news since you
  last looked: mentions of you ("Mentioned you", your name marked in the comment), new comments, status and
  assignee changes, and anything you mark unread. Your own changes don't count. It previews an issue beside the
  list, and read marks survive a cache reset. Recently viewed lists the issues you opened lately; Bookmarks
  keep issues, comments, lists and views at hand, for good or for a while.
- **The Issue view:** description and the filled custom fields (acceptance criteria, steps to reproduce)
  as rich text with inline images, attachments that open in Quick Look, pull requests at the top with their
  GitHub status (open, draft, merged, closed; through your own `gh` command line), web links, related issues and
  subtasks, and the activity: comments and Jira's history, newest first, with people's avatars. ⌘F finds words
  in the open issue and steps through the matches with ↩. A click opens an issue in the Preview beside the list
  or in the full view, per view, a double-click always in the full view; ⌥ + hover peeks at any issue. A click
  on an issue key copies it; Copy as Markdown copies the whole issue.
- **Quick changes:** with Settings → Connection → Allow changes to Jira on (off by default, and each kind of
  change on its own), assign an issue (I), move it to another status from its status square or with S (moves
  that need Jira's own screen open Jira), change its priority, rename it in place, add a web link, and comment
  in Markdown, with `@` to mention someone from the Space's team. Drag rows and cards onto another status, status
  type, priority or assignee group; only the moves Jira's workflow allows take the drop. Pick several issues
  (X, ⌘- or ⇧-click, or a group's checkbox) and change them at once from the bulk bar. The change shows at once;
  if Jira refuses it, the old value comes back. The confirmation offers the opposite change ("Change back to
  Jamie Doe"), which is a second change in Jira, not an undo.
- **A status bar:** under the panel, what Taskboard is asking Jira right now, and the sync state (a click
  syncs).
- **Notifications:** after a sync, while Taskboard isn't in front, macOS notifications for mentions of you and
  issues assigned to you (or every change of your issues, or none: Settings → Behavior), with buttons that open
  the issue or the inbox.
- **Keyboard first:** ⌘K finds issues by key or text and runs any command (`>` commands, `#` issues, `/` Spaces
  and lists), J/K move, every action has a menu item and a rebindable key, right-click menus offer the rest,
  and the `taskboard` command line drives the window from scripts.

| | |
|---|---|
| ![The Board layout of a Space, with labels on the cards](docs/screens/board-dark.png) | ![The Issue view finding a word: an inline image, web links, subtasks, an attachment and the activity with Jira's history](docs/screens/issue-light.png) |
| ![A filter list's Filter popover: its own conditions, a draft for this view and Save View](docs/screens/filter-dark.png) | ![A view tab's menu: rename, icon and color, duplicate, layout](docs/screens/menu-light.png) |
| ![The inbox, with what changed on each issue](docs/screens/inbox-dark.png) | ![The Table layout](docs/screens/table-light.png) |
| ![The command palette finding issues and actions](docs/screens/palette-dark.png) | ![A Space's settings: name, icon and color, client, layouts](docs/screens/space-settings-dark.png) |

All screenshots show made-up demo data from the debug build.

## Privacy

- A scoped API token needs the scopes in [docs/scopes.md](docs/scopes.md); `write:jira-work` only for changes.
- The API token lives only in the macOS Keychain; it is never written to the settings, the cache or the logs.
- Network traffic goes only to your Jira site and `api.atlassian.com`, through one allowlisted gateway that
  refuses anything but the reads Taskboard needs and its few changes (assignee, status, priority, title,
  comments, web links), which are sent once and only while you allow each of them. Profile pictures come from
  Atlassian's avatar host, without credentials.
- Pull request statuses come from your own `gh` command line (Homebrew), run with fixed arguments for GitHub
  pull request links only; Taskboard holds no GitHub token and opens no connection to GitHub itself.
- Jira data lives in memory only and is gone when Taskboard quits: nothing anyone wrote in Jira is written to
  disk. Your own setup (Spaces, lists, views, bookmarks, read marks) stays in
  `~/Library/Application Support/com.philippstracker.taskboard/`. Settings → Privacy & Data, File → Refetch from Jira…
  or `taskboard reset-cache --yes` fetches the issues again.

## Install

```sh
bun install
scripts/create-signing-cert.sh   # once per Mac, only without an Apple Development certificate
bun run tauri build && scripts/install.sh
```

This builds `Taskboard.app`, links it into `~/Applications` and the `taskboard` command into `~/.local/bin`.
It runs on macOS on Apple Silicon only.

## CLI

The `taskboard` command drives the running app the way the window does. It reads and moves around but
never changes Settings, and it never changes Jira.

| Command | Does |
|---|---|
| `taskboard` | starts Taskboard, or brings the running one to the front |
| `taskboard --hidden` | starts without opening the window; a running instance stays as it is |
| `taskboard --log-level <error\|warn\|info\|debug\|trace>` | overrides the log level for this run |
| `taskboard --version`, `--help` | prints and exits |
| `taskboard show`, `focus`, `hide`, `quit` | shows the window (`focus` also brings it to the front; both start Taskboard if needed), hides it, quits |
| `taskboard status` | the version, the window, where it is (`at: NW Website relaunch › Board`), the sync and each Space's cached and open issues |
| `taskboard open [-n] <KEY>` | opens an issue (`NW-12`, any case) in the full Issue view over its Space, starting Taskboard if needed; `-n`/`--new-tab` in a new tab |
| `taskboard spaces` | the tracked Spaces with their ids and keys; `*` marks the open one |
| `taskboard filters [SPACE]` | Everything, Home's lists and every Space's filter lists (`NW/Open bugs`) with their ids and issue counts |
| `taskboard views [LEVEL]` | a level's views with their ids and layouts (default: the open level) |
| `taskboard current [--all]` | the key of the issue the current tab shows (its Issue view, else its preview), nothing on a list; `--all`: one line per tab, its issue's key or its level's id (what `go` takes) |
| `taskboard go [-n] <LEVEL> [VIEW]` | opens a level at a view, or at the one it showed last; prints where it went; `-n`/`--new-tab` in a new tab |
| `taskboard me [on\|off]` | shows only my issues in the current view; without an argument it flips |
| `taskboard layout <list\|board\|table>` | shows the current view as a list, a board or a table |
| `taskboard search <WORDS…>` | cached issues by key or text, as the command palette finds them |
| `taskboard sync [--full]` | fetches what changed in Jira now (`--full`: every issue of the sync scope); returns at once |
| `taskboard reset-cache --yes` | empties the local copy of Jira and fetches it again; Spaces, filter lists, views and bookmarks stay |

A `LEVEL` is `everything`, `viewed` (Recently viewed), `pinned` (Bookmarks), a Space's key or name, a filter list's name (`KEY/name` when
two Spaces have one of that name) or any id from `spaces` and `filters`. A `VIEW` is a view's name or id. A
unique start of a name is enough. `--json` prints any reply as JSON.

Every command except `show`, `focus`, `open` and `go` needs Taskboard running. Exit codes: 0 ok, 1 Taskboard
refused the request (the reason is printed), 2 bad arguments or "Taskboard isn't running".

```sh
taskboard go NW Board && taskboard me on
taskboard search "login page" --json | jq -r '.[].key'
taskboard status --json | jq .place
taskboard open "$(pbpaste)"
```

## Docs

[docs/README.md](docs/README.md) is the index of the technical documentation.

## License

MIT, see [LICENSE](LICENSE).
