# 0078. A usage log records what the owner does

## Status

Accepted (2026-12-15). Inherits the family decision `usage-log` (Core); Taskboard built it first, and Burrow
took it in with 0.12.0. Owner, 2026-12-15: build it here; a `view` names the kind of page only.

Updated (2026-12-15): the writer, the events and the page's recorder are Burrow's (`burrow_core::usage`,
`burrow_tauri::usage`, `@burrow/ui`); `src-tauri/src/usage/mod.rs` keeps the source, the switch, `usage_record`
and Show Usage Log.

## Context

The owner wants to read, after some weeks, how each app of the family is used: what is done when, what goes
unused, where two apps could hand over to each other. The diagnostic log is rotated and mixed with warnings.

## Decision

- **One line per event** in `<log dir>/usage/usage-YYYY-MM.jsonl` (Burrow's `UsageLog`):
  `{"v":1,"at":"<local time with offset>","app":"taskboard","build":"<version>","event":…}`.
- **Events** (Burrow's `UsageEvent`): `launch` (`how`: dock, login, cli), `quit`, `window` (`main` or `settings`;
  open, focus, close), `view` (`issue`, `list/<layout>`, `bookmarks`, `sync`, `settings/<page>`), `command`
  (`id`, `via`: key, menu, palette, notification, cli, link), `overlay` (sheet or popover, open or close),
  `error` (the kind of an error the owner saw).
- **Where they are recorded:** where every action passes. Rust: launch and quit (`app.rs`), the windows
  (`window`), the bus's `spawn` (menu bar, notification buttons), links (`remote/links.rs`) and command line
  requests (`remote::handle`, as `cli:<Request>`). The page (`@burrow/ui`'s recorder, set in `src/modules.ts`): every page command through one
  wrapper (`commands/index.ts`, via key unless `runVia` says palette), the palette's Rust commands, the shown
  page (`MainBody`, `Window` for the Issue view, the Settings window), Burrow's overlay registry, and `fail` (the error's kind). A page
  command a menu started was recorded by Rust already (`runVia(null)`).
- **No content:** ids and kinds only. A family command drops its argument (`issue:open:NW-1` is `issue:open`);
  text from the page is cut to id characters (`usage_record`); a view never names the issue or list; page menu
  rows (which can name people or statuses) and buttons that act without a command id aren't recorded.
- **Writing:** a thread appends each batch in one write, files 0600 in a 0700 folder; a failed write drops the
  lines. Files older than 12 months go at launch. The queue is written out at quit.
- **Switch:** Settings → Privacy & Data → Record usage (on by default, `privacy.recordUsage`) and Show Usage
  Log (`app:usageLog`). The debug build records into its own log folder (ADR 0011).

## Consequences

- A new command is recorded without code of its own.
- `no-issue-data-on-disk.md` lists the usage log among what may be stored.
- Overlays are recorded by kind only: Burrow's registry knows no names and no way of closing (a candidate
  for Burrow).
