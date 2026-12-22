---
name: ship-step
description: Finish a development step in Taskboard - clean up and review the code, run tests and lint through the ci agent, build and launch the app, then commit. Use at the end of every feature or change.
---

1. Run the `burrow:clean-up-code` skill on the diff since the last release (scope: the last tag,
   `git describe --tags --abbrev=0`; it includes the uncommitted changes), since step 7 releases it.
2. Spawn one `review-code-cleanliness` agent per changed source file (`review CHANGES in <file>`), in
   parallel. Apply the findings that hold; weigh the `Consider` questions and mention open ones in the report.
   Read the diff once against `.claude/rules/robustness.md`: a new command (async when it does I/O?), a new
   lock, timer, subprocess, file write, log line, link action, key handler, query or draft field.
3. Run `cargo fmt --manifest-path src-tauri/Cargo.toml`, then spawn one `ci` agent for "All unit tests", then
   "Lint" (one after the other: both regenerate `src/api/types.gen.ts`; start neither while an edit is
   still in flight). If the change touches a module with
   `#[ignore]` integration tests, also run "Integration". Fix failures (test fixes go back to the
   `write-*-unit-test` agent) and run `ci` again until green.
4. `bun run build:app`, then `scripts/dev/launch.sh [flags]` (flags only: a subcommand makes the process
   look like a CLI call to `scripts/app-pids.sh`). This restarts the debug app on the user's
   terminal screen without taking focus; never use `open` (it steals focus on the user's
   other screen). The debug app is never installed: call its CLI by path
   (`src-tauri/target/debug/bundle/macos/Taskboard (Debug).app/Contents/MacOS/taskboard`), not `taskboard`.
   Drive the UI with `scripts/dev/js.sh '<js>'` (fire-and-forget; wrap code in an IIFE, the store is
   `window.taskboard`) and check it with `scripts/dev/screenshot.sh <png>`. For UI changes, run
   `scripts/dev/e2e.sh`: it fails when the panel, toolbar, first row or a clicked control moved. Never use
   AppleScript clicks or keystrokes; they need focus. When the checks are done, quit the debug app fully
   (`scripts/stop-app.sh` with the CLI path above). Where the debug build replaces a
   real path with a stand-in (the fake Jira, demo pull request statuses), say in the report that the release
   path was covered by tests only.
5. Update the affected `docs/` page if behavior, commands, files or extension points changed (a new module
   goes into the repository map and `CLAUDE.md`; a new timer into the timer list); add an ADR for a new
   decision, or update the ADR of one that changed. Check that no real data slipped into code, docs or
   screenshots (`.claude/rules/demo-data.md`).
6. Stage the step's files by path (check `git status` for stray files), then commit following
   `.claude/rules/commits.md`. Never push. Then update `docs/plan/` (`.claude/rules/plan.md`): set the
   step to DONE, delete its file, and add what the owner should see to `review.md`.
7. Choose the bump from `git log v<last>..HEAD` (`git describe --tags --abbrev=0` names the last; with no
   tag yet, from the commit "Set the version to 1.0.1") per ADR 0065: minor for new features, visible
   behavior and changes that break existing use, patch otherwise. Major only with the owner's explicit
   approval, asked first. Output a sibling app reads (`taskboard open <KEY>`, the `issue/<KEY>` link; ADR 0070)
   stays compatible: a new subcommand or argument is fine; renaming or removing one or changing what it takes
   needs the owner's approval, asked first, and goes into the report with what Daybook has to change. Run
   `bun run release major|minor|patch` (in the
   background; it takes minutes): `scripts/install.sh` installs the release build as
   `~/Applications/Taskboard.app` and `taskboard`, and restarts the running app on it, so the user's app
   always matches the last commit; then the script commits "Release X.Y.Z" and tags `vX.Y.Z` (never pushed).
8. If this step added an ADR that other apps of the family could share, name it in the report as a catalog
   candidate for a Burrow session (the `burrow` plugin's `app-blueprint` skill, mode `record`); never edit the
   catalog from here.
9. Report to the user: what changed, the `ci` summary, what was checked in the running app, any step that
   was skipped and why, the open items of `docs/plan/review.md`, and that the release app was installed with
   its new version.
