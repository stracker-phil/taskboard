# Testing and dev tooling

## Commands

Coding agents don't run these themselves. They hand test writing to the `write-ts-unit-test` and
`write-rust-unit-test` agents and runs to the `ci` agent (`.claude/agents/`), so test code and test output
stay out of the main context ([`.claude/rules/testing.md`](../.claude/rules/testing.md)).

| Command | Runs |
|---|---|
| `bun run test` | Vitest UI tests (`test:ui`), then the Rust tests (`test:rust`) |
| `cargo test --manifest-path src-tauri/Cargo.toml -- --ignored` | the slow `#[ignore]` tests on temp folders (the app's stores and database in a temp folder); the `ci` agent's integration suite |
| `bun run lint` | regenerates the IPC types and fails when `src/api/types.gen.ts` changed, then `tsc --noEmit`, `eslint .` (type-checked `typescript-eslint`, `react-hooks`) and `cargo clippy --lib --bins -- -D warnings` (production code only) |
| `cargo fmt --manifest-path src-tauri/Cargo.toml` | Rust formatting (run before lint) |

Unit tests and lint never run at the same time: both regenerate `src/api/types.gen.ts`.

## Agents

| Agent | Does |
|---|---|
| `write-rust-unit-test` | writes Rust unit tests (`mod tests`) and integration tests; never runs them |
| `write-ts-unit-test` | writes Vitest tests next to components, mocking only `src/api`; never runs them |
| `ci` | runs one suite and replies with a pass/fail summary |
| `review-code-cleanliness` | reviews a changed file for structure, comment noise, boundaries and over-engineering |

The `ship-step` skill chains cleanup, review, `cargo fmt`, `ci`, build, launch, quitting the debug app, commit and
the release (a major version only with the owner's approval, [ADR 0065](adr/0065-a-major-version-needs-the-owners-approval.md))
at the end of every step.

## Rust

- **Unit tests** sit next to the code in `#[cfg(test)] mod tests`, named as behavior sentences, with exact
  and table-driven assertions.
- **Helpers** live in `src-tauri/src/test_support/`: `temp_config_dir` (Burrow's `test_util`), builders, fakes and the
  demo seed. They compile under `cfg(any(test, feature = "test-util", debug_assertions))`
  ([ADR 0006](adr/0006-test-doubles-behind-test-util.md)).
- **Contracts:** `lib.rs` tests compare `APP_NAME`, `IDENTIFIER` and `LINK_SCHEME` with both Tauri configs and
  keep the version equal in `Cargo.toml`, `tauri.conf.json` and `package.json`; each `#[ts(export)]` type has an
  `export_bindings_*` test (`bun run types`). What Daybook calls (`taskboard open <KEY>`, the `issue/<KEY>` link) is
  pinned in `cli/tests.rs` and `links.rs` ([ADR 0070](adr/0070-daybook-reaches-taskboard-through-its-cli-and-links.md)).
- **No network** (`tests/no_network.rs`): Burrow's `no_network` check on `Cargo.toml` and `cargo tree`; only
  the Jira gateway's `reqwest` (and the `hyper` and `rustls` it resolves to) may appear
  ([ADR 0020](adr/0020-jira-site-and-atlassian-gateway-are-the-hosts.md), [ADR 0025](adr/0025-all-jira-traffic-goes-through-one-allowlisted-gateway.md)).
- **Performance** (`tests/performance.rs`, ignored): `synthetic(5000)` synced from the fake Jira into a temp
  database; the median of 20 `view_rows` runs (Everything by status, by project, with a text narrowing) stays
  under 50 ms and of 20 `sidebar_tree` runs under 20 ms. The limits hold for the release profile
  (`cargo test --release --test performance -- --ignored`); debug builds get ten times as much.
- **Sync stress** (`tests/sync_stress.rs`, ignored): the same 5,000 issues with 20,000 comments go through a
  full sync, a delta sync of 50 edits, a reconcile of 100 deletions and `Db::compact_cache` after untracking
  most projects (`FakeJira::seed_comments` seeds the comments in one pass).

## Frontend

- `*.test.ts(x)` next to their code; `src/test-setup.ts` installs `@burrow/ui/testing`'s DOM stubs (a Mac, so
  `Mod` is ⌘) with a fresh clipboard per test, and resets the window's state after each.
- Only `src/api` is mocked, with `createApiMock()` (`src/test/apiMock.ts`): Burrow's `mockApi` around
  Taskboard's defaults, one `createEventHub` per mock that `emitEvent(api, event, payload)` fires; fixtures in
  `src/test/`.
- Testing Library queries by role or text, `userEvent` for interactions.
- Guards, on the checks of `@burrow/ui/testing`, each with a planted offender: `src/test/boundary.test.ts` (Tauri
  imports only in `api.ts` files), `src/styles/colors.test.ts` (no color literal outside the palettes, matching
  palettes), `src/styles/scrollers.test.ts` (scroll areas share one rule). `src/styles/contrast.test.ts` measures the
  palettes' pairs; `src/commands/menuTitles.test.ts` holds a command's title to its menu item's.

## Demo data

The debug app, the tests and the README screenshots share one made-up data set in `src-tauri/src/test_support/`
([ADR 0011](adr/0011-debug-build-is-a-separate-app-with-demo-data.md),
[`demo-data.md`](../.claude/rules/demo-data.md)): `test_support::demo`, a made-up Jira site shaped like Jira's
answers. The fake Jira (`test_support::fake_jira`, [jira.md](jira.md#the-fake-jira)) serves it.

The debug app never seeds its database directly ([ADR 0022](adr/0022-the-debug-build-syncs-from-a-built-in-fake-jira.md)):
it starts the fake at `http://127.0.0.1:47470` with the demo site dated to today, connects to it on its first
launch (`alex.morgan@example.com`, a demo token held in memory, ADR 0021), tracks the five demo Spaces and
runs a full sync, so every screen goes through the real sync. `taskboard dev drift` (the debug binary) changes
the demo site the way a working day would (a comment, a status, a priority, a new and a deleted issue, and a
comment and a priority change by the app account Test Runner, which stay read while automations are ignored); the
next sync picks it up. `taskboard dev seed-synthetic 5000` serves 5,000 generated issues instead and resyncs
from an empty cache, for scrolling and timing checks; to go back, quit and restart the debug app. To start over, quit the debug app and delete
`~/Library/Application Support/com.philippstracker.taskboard.debug/`.

## Driving the app

The dev scripts work without stealing focus, so the app can run on a second screen while you or an agent
keep typing in the terminal. They are macOS-only (zsh, Swift, `screencapture`, `python3`).

| Script | Does |
|---|---|
| `bun run build:app` | builds the debug bundle `src-tauri/target/debug/bundle/macos/Taskboard (Debug).app` (`tauri.debug.conf.json`, `VITE_DEV_HOOKS=1`) |
| `scripts/dev/launch.sh [cli args]` | refuses a bundle older than the sources, signs it, restarts only the debug app next to the terminal window, without focus. Log: `$TMPDIR/taskboard-dev.log`; terminal app: `$TASKBOARD_DEV_TERMINAL` (default `Terminal`) |
| `scripts/stop-app.sh <path/to/taskboard>` | quits the release or debug app the CLI path names and waits until it is gone, however it was started (`--hidden`, `--log-level <level>`; `scripts/app-pids.sh` finds it); run it with the debug bundle's CLI after testing |
| `scripts/dev/js.sh '<js>'` | runs JavaScript in the running debug app over its socket. Fire-and-forget; wrap code in an IIFE; the store is `window.taskboard`, the open confirm, prompt or menu `window.taskboardOverlays` (`askedConfirmation()?.answer(true)`, `shownMenu()?.entries[0].run?.()`); a first line `@<label>` targets another window |
| `scripts/dev/e2e.sh [level] [view]` | checks that nothing jumps in the running debug app: opens the view (default `NW` "All issues"), clicks Me twice and drags the first row, comparing the content panel, the toolbar, the first row and the clicked control before and after each step; prints the drift and exits 1 when anything moved. Run it for UI changes |
| `scripts/dev/screenshot.sh [@settings] out.png [--overlay]` | captures the debug app's largest window, also in the background; `@settings` the Settings window (it paints only while partly visible); says so when the screen is locked |
| `scripts/dev/screenshot-looks.sh <dir>` | captures the window in the current macOS mode's palette ([ux.md](ux.md#palette-checks)) |
| `scripts/dev/screens.sh [dir]` | captures the README screenshots (default `docs/screens/`, `<name>-light.png` or `<name>-dark.png`) from the debug build on a fresh demo seed: moves the debug data folder aside, drives the window with the `taskboard` CLI (`go`, `open`, `views`, `dev drift`) and `js.sh` (the Appearance setting, Subtasks, a Filter draft, a context menu, the palette) and restores the folder afterwards; macOS's own appearance stays as it is |
| `bun run release major\|minor\|patch\|X.Y.Z` | `scripts/release.sh`: needs a clean tree, moves the version forward in `package.json`, `tauri.conf.json`, `Cargo.toml` and `Cargo.lock`, builds the release `.app` (no `.dmg`: nothing uses it), runs `scripts/install.sh` (signs it, links `~/Applications/Taskboard.app` and `~/.local/bin/taskboard`, restarts a running release app on it and leaves a debug app alone), then commits "Release X.Y.Z" and tags `vX.Y.Z`, and runs `scripts/clean-build.sh`; a failed build restores the version ([ADR 0065](adr/0065-a-major-version-needs-the-owners-approval.md)) |
| `scripts/clean-build.sh` | removes the app's own debug artifacts (each test rebuild leaves a copy) and the incremental caches; compiled dependencies stay. The dev profile keeps only line tables, dependencies no debug info (`Cargo.toml`), so `target/` stays small |

Never use `open` or AppleScript clicks and keystrokes to drive the app: they take focus.

### Signing

macOS keys privacy grants and Keychain trust to identifier + certificate
([ADR 0053](adr/0053-builds-are-signed-with-an-apple-development-certificate.md)). `scripts/sign-app.sh` signs
with `TASKBOARD_SIGN_IDENTITY`, else an `Apple Development` certificate (Xcode, a free Apple ID), else the
`Taskboard Local Signing` certificate of `scripts/create-signing-cert.sh` (run once per Mac), else ad hoc. Every build is
signed with the hardened runtime ([ADR 0049](adr/0049-hardened-runtime-strict-csp-and-no-navigation.md)).
