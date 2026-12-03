# 0059. Unread issues are listed in one inbox

## Status

Accepted (2026-11-10). Owner's request after several weeks of use.
2026-12-03: folded in 0046 (Unread as a mode of every view).

## Context

The owner reads news per Space and per list, so first a Home list "Unread" and then an app-wide "Unread only"
mode (`modes.unreadOnly`) narrowed every view and the sidebar counts to unread issues, tinted changed rows and
kept read issues listed until the owner left the place (`NavStore.read_here`). In use it confused: an issue
marked read stayed after turning the mode off, and the markers were everywhere.

## Decision

- One place lists unread issues: the inbox, a dropdown under a bell in the content panel's top-right corner, on
  every page (`src/inbox/`). The bell's badge counts unread tracked issues (`inbox::count`); which changes make
  an issue unread is [ADR 0068](0068-notification-settings-decide-what-counts.md)'s.
- Opening it snapshots the unread issues in Rust (`inbox_open`, `InboxSession` in `AppState`) with each one's note
  (`changes::sentence`). While open, `inbox_rows` lists the snapshot with the current read state: a read row stays,
  dimmed, in place. Closing forgets the snapshot; the next open lists what is unread then.
- Its keys are commands of an `inbox` scope that shadows `main` while open (J/K, ↑/↓, M, ↵, ⌘↵, ⇧⌘A, ⎋).
  ⇧⌘U toggles it; the Go menu, the palette and a notification's "Show Notifications" (`inbox:show`) open it.
- Views, sidebar counts and rows don't depend on read state. An issue's own "Since yesterday" line, its activity
  divider and the M key stay: they describe the issue, not a list.
- Rejected: one Unread list on Home (didn't say where the news was); an "Unread only" mode of every view, with
  unread sidebar counts, row tints and a per-list Mark all as read (read rows stayed or vanished in confusing
  ways, markers everywhere); a mode per view or per list (the sidebar's counts would mean different things).

## Consequences

- Reading never moves a row.
- The inbox is one more overlay with its own keys; a child scope keeps them from clashing with the list's.
