# 0066. Jira data lives in memory only; no issue text on disk

## Status

Accepted (2026-11-12). Owner's decision after using memory mode.
2026-12-03: folded in 0057 (memory only as an opt-in beside `cache.sqlite`).

## Context

The Jira mirror holds company data (issues, comments, people). In `cache.sqlite` it sat on the Mac's disk while
the app ran, and a crash left it there; clearing it on quit didn't change that. Every read path joins `local` and
`cache` tables in one SQL statement, so replacing SQLite with Rust structs would mean rewriting all of them. The
owner tried an in-memory cache as an option, kept it on, and wants it to be the only way.

## Decision

- **The mirror is an in-memory SQLite database attached as `cache`** (`db::connection::Cache`): `ATTACH
  'file:/taskboard-cache-<uuid>?vfs=memdb' AS cache` on every connection. The memdb VFS shares one database by
  name between a process's connections; a keeper connection holds it open. The name is new for every cache, so
  two `Db`s (tests) never share one. It is empty at launch and gone at quit.
- Not `mode=memory&cache=shared`: shared-cache mode answers `SQLITE_LOCKED`, which the busy timeout doesn't wait
  for; memdb answers `SQLITE_BUSY`, which it does.
- A `cache.sqlite` an earlier version left is deleted at launch. Reset Cache (Refetch from Jira) drops the keeper,
  attaches an empty cache and syncs again.
- **Standing rule** (`.claude/rules/no-issue-data-on-disk.md`): nothing a person wrote in Jira is written to disk;
  files hold ids, keys, timestamps and the owner's own setup. Logs name issues by key. Exceptions: the record of
  changes sent to Jira keeps picked values in full and typed text as its first 10 characters and length
  (`writes::sent::typed`); Quick Look previews download an attachment to the Caches folder, deleted at launch and
  quit; a file the owner downloads or saves on purpose is theirs
  ([ADR 0035](0035-attachments-preview-in-quick-look.md)).
- Rejected: a disk cache (company data on disk); clearing the file on quit (`sync.clearCacheOnQuit`; on disk while
  running and after a crash); memory only as an opt-in (`sync.memoryOnly`, the first step; two cache kinds to keep
  working for no remaining reason).

## Consequences

- Every launch runs a full sync before lists fill; the owner accepted that.
- The memdb uses a rollback journal in memory: a write blocks readers for its transaction, which the busy timeout
  covers; the sync writes in short page transactions. Memory use grows with the cache.
- Read marks, bookmarks and the setup survive in `local.sqlite`; changes recorded before a quit are gone, so the
  inbox starts from what the first sync finds (`sync::news`).
