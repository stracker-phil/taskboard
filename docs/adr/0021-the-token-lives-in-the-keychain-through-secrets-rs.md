# 0021. The API token lives in the Keychain through `secrets.rs`; the debug build keeps a demo token in memory

## Status

Accepted (2026-10-28), confirmed by the owner. The spec names the `keyring` crate; Taskboard ports Daybook's
`secrets.rs` instead.
2026-12-03: folded in 0026 (the debug build's demo token in memory).

## Context

The Jira API token grants the owner's access to every project. The spec requires it to live only in the macOS
Keychain (service `Taskboard`, account = the email), never in SQLite, config files, logs or crash reports.
Daybook already keeps a token this way, with a test double. The Keychain item's partition list names the exact
build for an app without an Apple Team ID, so a rebuilt app asks for the login password when it first reads the
token; the debug build is rebuilt many times a day and only talks to the fake Jira, which accepts any token.

## Decision

- `secrets.rs`: a `SecretStore` trait, `Keychain` on `security-framework` generic passwords, and `Secret`, whose
  `Debug` hides the value and whose memory is wiped on drop. `FakeSecrets` (test support) stands in for tests.
- **Release builds** use `Keychain`: service = `APP_NAME` (`Taskboard`), account = the email.
- **Debug builds** use an in-memory `SecretStore` holding the demo account's demo token (`state.rs`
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
