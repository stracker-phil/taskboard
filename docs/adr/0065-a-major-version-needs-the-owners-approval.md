# 0065. Every release build gets a new version; a major one needs the owner's approval

## Status

Accepted (2026-11-11). Inherited from the family catalog (release-versions; reference: TimeTracker ADRs 0043 and
0047).
2026-12-03: folded in 0054 (every release build gets a new version, breaking changes as major).

## Context

`bun run release` rebuilt and installed the app under an unchanged version, so installs could not be told apart
and it was unclear which commit the installed app runs. Taskboard is a personal tool with one user, who also
writes the scripts that use it, so a major version signals breakage to consumers it doesn't have.

## Decision

- `bun run release major|minor|patch|X.Y.Z` (`scripts/release.sh`) is the only way to release. It needs a clean
  working tree, moves the version forward in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`
  and `src-tauri/Cargo.lock`, builds and installs (`scripts/install.sh`), then commits "Release X.Y.Z" and tags
  `vX.Y.Z` locally. A failed build puts the version files back; a tagged version is never built again.
- The bump is chosen from `git log v<last>..HEAD`: **minor** for new features, visible behavior and changes that
  break existing use (CLI, links, stored data without migration, a removed feature); **patch** for fixes, polish,
  performance and docs only.
- **A major bump needs the owner's explicit approval**, asked before releasing; never chosen from the log alone.
- Rejected: releasing under an unchanged version (installs can't be told apart); semver's strict major for
  breaking changes (the first rule; it signals breakage to consumers Taskboard doesn't have).

## Consequences

- The installed app's version names one commit, and `git log vA..vB` lists what a release brought.
- Every release adds a commit and a tag; a wrong bump is fixed by the next release, never by moving a tag.
- Versions grow by minor and patch; a major marks what the owner calls one.
