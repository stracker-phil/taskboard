# 0019. Two SQLite databases through rusqlite: the owner's setup in a file, the Jira cache in memory

## Status

Accepted (2026-10-28), confirmed by the owner. The spec's single database file is split in two.
2026-12-03: the cache is in memory, as [0066](0066-jira-data-lives-in-memory-only.md) decided.

## Context

Taskboard mirrors Jira into SQLite and reads only from it. The spec's "Reset cache deletes the file" would
also delete what the owner built by hand: filter lists, views, pins, Space settings and status overrides.
TimeTracker uses sqlx with a pool; Taskboard's spec picks rusqlite, and one user needs no pool.

## Decision

- **Two databases:** `local.sqlite` in the config dir (the owner's setup) and the Jira cache (the mirror, its
  change log and search index), an in-memory database ([0066](0066-jira-data-lives-in-memory-only.md)). Every
  connection opens the local file and `ATTACH`es the cache as `cache`, so one query can join both. Reset cache
  replaces only the cache; the next full sync refills it.
  The site and the connection live in `settings.json`, never in either file; the token lives in the Keychain.
- **rusqlite** with the bundled SQLite (FTS5 included; the app refuses to start without it). WAL for the file,
  `synchronous=NORMAL`, foreign keys on, a 5 s busy timeout. One writer connection and two readers; every call
  runs on a blocking thread.
- **Migrations** are numbered SQL files per database (`migrations/local/`, `migrations/cache/`), embedded in the
  binary and counted by `PRAGMA user_version`. A shipped migration is never edited. A file from a newer
  Taskboard is refused, never touched.
- **One write path:** `Db::write` runs a closure in a transaction and, after the commit, announces what the
  closure recorded (`issues_changed`, `local_changed`).
- **Search keeps its text:** `issue_fts` is a normal FTS5 table, so search can show snippets.
- **Extra columns** the UI filters on (sprint state, comment count, status category, …) are stored on `issue`.
- The config dir is the bundle identifier's (`com.philippstracker.taskboard`), so the debug app has its own.

## Consequences

- No foreign keys across the two databases; code removes local rows a vanished project leaves behind.
- The file is 0600 in the 0700 config dir; FileVault encrypts it at rest.
- `docs/data.md` lists every table and which columns are Jira's and which are the owner's.
