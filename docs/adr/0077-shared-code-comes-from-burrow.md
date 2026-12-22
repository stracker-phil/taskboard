# 0077. Shared code comes from Burrow at a pinned tag

## Status

Accepted (2026-12-02). Owner's request.

Updated (2026-12-03): the adoption is done; Taskboard pins Burrow 0.5.0.

Updated (2026-12-04): Taskboard pins Burrow 0.6.0.

Updated (2026-12-03): Burrow's errors reach `AppError` through `from_burrow_errors!`.

Updated (2026-12-22): Taskboard pins Burrow 0.14.0; shortcuts are saved as one edit per change;
the launch (`cli`), the socket's error and quit (`remote`) and the error JSON (`error_json`), `PageLaunches`,
`window::run_event`, `folders` and `Plan::commands` replaced Taskboard's own. `ui_state.json` and `places.json` don't use
`JsonStore::coalescing`: its failed write is only logged, and Taskboard shows one. On the page, `WindowRoot`,
`useSettingsRoute`, `createAutosave` and `useListen` did the same; `useElementWidth` stays, as `useElementSize` measures the
outer width, and the palette lists the menus itself, not with `menuPaletteRows`, as a `page:` item takes its page command's
key and is left out while that can't run. Buttons, `HistoryButtons` and
`SearchField` give the look; the sidebar rows, `EmptyLevel`, `BodySkeleton`, `Disclosure` and `AccentPicker` stay
Taskboard's (`docs/ux.md` says why).

Updated (2026-12-16): Taskboard pins Burrow 0.13.0; the settings and shortcuts stores report a moved-aside
file through Burrow's `loaded()`.

Updated (2026-12-15): Burrow 0.12.0: the usage log's writer and recorder, `copyWithToast` and
`KeybindingsStore`'s load report replaced Taskboard's own (ADR 0078).

Updated (2026-12-15): Taskboard pins Burrow 0.11.0; `MainWindow`, `fs::write_new`, `Splitter`, `withBinding`,
`revealIn`, the status types and `MarkdownEditor` replaced Taskboard's own code (`docs/architecture.md`, Design
rules 13).

## Context

Taskboard carried its own copies of code the family's apps share: the palette and controls CSS, menus, sheets,
toasts, key handling, page commands, the Settings kit, the query client, the JSON store, the instance lock and
socket, the command bus and the menu bar. Most of Burrow (`../burrow`, `github.com/stracker-phil/burrow`), the
family's shared library, was built from these copies; the other apps carry their own, drifting copies of the same
pieces.

## Decision

- Taskboard depends on Burrow at a release tag: `@burrow/ui` (`package.json`, TypeScript source compiled by the
  app's Vite and Vitest) and `burrow-core` / `burrow-tauri` (`src-tauri/Cargo.toml`, git dependencies). A local
  path pin is for working on both at once and never committed.
- Where Taskboard has a copy of a Burrow module, the copy goes and Burrow's export takes its place. What Taskboard
  adds (its texts, its log, its store, `AppError`) stays in one thin wrapper at the old path, so pages import the
  wrapper and an upgrade touches one file.
- Shared modules never see `AppError`: each returns its own error, which says its class, and `error.rs` maps
  the classes to `AppError` in one function, `from_burrow`, with one `from_burrow_errors!` line listing the
  errors (`SaveError`, `BusError`, `KeyError`). Burrow's `Unavailable` (a disabled command) is
  `invalid_input`.
- `src/styles/index.ts` imports `@burrow/ui/styles.css` whole, after the palettes and before Taskboard's own
  stylesheets. Burrow's rules sit in the `burrow` cascade layer, so any unlayered rule of Taskboard wins over
  them; an override never needs a longer selector or `!important` to beat Burrow.
- The test setup and guards come from `@burrow/ui/testing`: the DOM stubs, `resetWindowState` after every test, and
  the source, style, palette and import checks.
- An upgrade is one step, "Update Burrow to X.Y.Z", following the migration notes in Burrow's `CHANGELOG.md`.
- Where Burrow's look differs from Taskboard's, Burrow's default wins and `docs/ux.md` follows.
- A module that does not fit is changed in Burrow, released as a new tag, and adopted from there; Taskboard
  never patches Burrow's code.
- Rejected: copying Burrow's files into the repo (the drift this ends); a path dependency on the sibling folder
  (a fresh clone could not build).

## Consequences

- Building needs network access to GitHub once per new tag (Cargo and bun cache it). The no-network decision
  (ADR 0020) is about what the running app reaches, not the build.
- `burrow-tauri` brings `tauri-plugin-autostart` into the build even while Taskboard does not register it.
- Taskboard's look and key labels follow the family's (`⇧⌘K`, the accent menu highlight).
- Every module Taskboard had a copy of is Burrow's now; the pin is `v0.14.0` in `package.json` and
  `src-tauri/Cargo.toml`. A Burrow export Taskboard has no copy of is adopted only as a feature of its own.
