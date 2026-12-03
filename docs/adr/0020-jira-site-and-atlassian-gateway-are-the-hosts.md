# 0020. The app talks only to listed hosts: the configured Jira site and api.atlassian.com

## Status

Accepted (2026-10-28). Inherited from Daybook ADR 0020 (listed hosts).
2026-12-03: folded in 0013 (one constant host list).

## Context

A task manager holds private plans. Each integration is a reason to send data out, and a dependency that pulls
in a client of its own can talk to anything. Taskboard's main host is the owner's own Jira site
(`<site>.atlassian.net`), known only at runtime. Scoped API tokens call a second host, the Atlassian gateway
`api.atlassian.com`, with the site's cloud id in the path. Tests and the debug build need a Jira that holds
demo data and never reaches the internet.

## Decision

- **Local first.** The app works offline; the network is only for Jira. Adding a host needs an ADR and a row in
  `docs/adapting.md`. Tokens live in the Keychain
  ([ADR 0021](0021-the-token-lives-in-the-keychain-through-secrets-rs.md)), never in a file or a log.
- **The host list is per connection.** The one HTTP client (`jira::gateway::http`,
  [ADR 0025](0025-all-jira-traffic-goes-through-one-allowlisted-gateway.md)) takes its hosts when it is built;
  `Site::hosts()` gives the configured site and `api.atlassian.com` (`net::GATEWAY_HOST`). `Http::allows` refuses
  any other host and anything but `https`.
- The site URL must be a Jira Cloud address (`https://<name>.atlassian.net`); `jira::site` refuses others.
- Plain `http` to `127.0.0.1` is allowed only under `cfg(any(test, debug_assertions))`, for the built-in fake
  Jira ([ADR 0022](0022-the-debug-build-syncs-from-a-built-in-fake-jira.md)). Release builds can't reach it.
- The webview loads nothing remote. Avatars come from one more host pattern, through Rust
  ([ADR 0032](0032-avatars-come-from-atlassians-avatar-host-through-rust.md)); rich text never references a
  remote address ([ADR 0036](0036-rich-text-renders-from-adf-not-renderedfields.md)).
- Rejected: a constant `HOSTS` list (Daybook's; the site is the owner's and known only at runtime); an HTTP
  plugin with a capability scope in the webview (the UI would hold the token).

## Consequences

- What leaves the Mac is reviewable in one place: `Site::hosts()`, `Http::allows` and `net::AvatarUrl`;
  `docs/adapting.md` lists the hosts.
- Opening a link in the browser is not network access by the app; it goes through `tauri-plugin-opener`.
