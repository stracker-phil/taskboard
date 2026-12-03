# 0021. The API token lives in the Keychain through `secrets.rs`; the debug build keeps a demo token in memory

## Status

Accepted (2026-10-28), confirmed by the owner. The spec names the `keyring` crate; Taskboard ports Daybook's
`secrets.rs` instead.
2026-12-03: folded in 0026 (the debug build's demo token in memory).
Updated (2026-12-03): the store, `Secret` and the test double come from Burrow's `burrow_core::secrets`; the
service and account stay as they were, so a saved token is still found.

## Context

The Jira API token grants the owner's access to every project. The spec requires it to live only in the macOS
Keychain (service `Taskboard`, account = the email), never in SQLite, config files, logs or crash reports.
Daybook already keeps a token this way, with a test double. The Keychain item's partition list names the exact
build for an app without an Apple Team ID, so a rebuilt app asks for the login password when it first reads the
token; the debug build is rebuilt many times a day and only talks to the fake Jira, which accepts any token.

## Decision

- `secrets.rs` is a thin wrapper on Burrow's `burrow_core::secrets`: the `SecretStore` trait, `Keychain` on
  generic passwords, `Remembered` (the read cache `JiraAccess` forgets when the connection is saved), and
  `Secret`, whose `Debug` prints `Secret(…)` and whose memory is wiped on drop. `MemorySecrets` stands in for tests.
  A failure is a `SecretError`, which becomes `internal` ("The Keychain failed: …") through its own `From` in
  `error.rs`, not `from_burrow_errors!` (Burrow classes it `Unavailable`, which Taskboard maps to `invalid_input`).
- **Release builds** use `release_keychain()`: service `Taskboard` (`RELEASE_SERVICE`, pinned by a test, since
  earlier versions saved the token under it), account = the email.
- **Debug builds** use a `MemorySecrets` holding the demo account's demo token (`state.rs`
  `secret_store`). They never touch the Keychain, so no prompt and no owner token can end up in them
  ([ADR 0011](0011-debug-build-is-a-separate-app-with-demo-data.md)). A token entered in the debug app's Settings
  lasts until it quits.
- The token never leaves Rust: no command returns it. `JiraClient` reads it per request to build the
  `Authorization` header, which is marked sensitive and never logged; `net::redact` strips `Authorization`
  values, `Basic`/`Bearer` tokens and the email from every log line it writes.
- Rejected: the `keyring` crate (a second, cross-platform abstraction over the same API, without the fake); the
  Keychain in debug builds too (a password prompt after each rebuild); storing the debug token in a file (a real
  token typed into the debug app would land on disk).

## Consequences

- A test never touches the real Keychain.
- The release build reads its token without a prompt only when signed with a Team ID
  ([ADR 0053](0053-builds-are-signed-with-an-apple-development-certificate.md)); otherwise macOS asks once after
  each new build.
