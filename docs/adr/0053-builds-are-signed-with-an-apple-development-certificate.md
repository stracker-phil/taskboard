# 0053. Builds are signed with an Apple Development certificate, a local one as the fallback

## Status

Accepted (2026-11-03). Owner's report.
2026-12-03: folded in 0015 (the local certificate first, inherited from DataBee, TimeTracker and Daybook).

## Context

macOS keys privacy grants (Accessibility) and Keychain trust to the app's designated requirement. Signed ad hoc,
that is the build's hash, so every rebuild asks again. A self-signed certificate keeps the grants, but the
Keychain item's partition list admits an app without a Team ID only by its code hash, which changes with every
build: every new release build asked for the login password before it read its token
([ADR 0021](0021-the-token-lives-in-the-keychain-through-secrets-rs.md)), and "Always Allow" covered one build.

## Decision

- `scripts/sign-app.sh` signs with `$TASKBOARD_SIGN_IDENTITY`, else the first valid "Apple Development"
  certificate (made in Xcode → Settings → Accounts → Manage Certificates; a free Apple ID is enough), picked by
  its hash because an expired certificate may share its name, else the "Taskboard Local Signing" certificate of
  `scripts/create-signing-cert.sh` (self-signed, once per Mac), else ad hoc with a warning. The Apple
  certificate carries a Team ID, so the Keychain admits every build of that team after one "Always Allow".
- `scripts/dev/launch.sh` signs the debug bundle and `scripts/install.sh` the release bundle, each with its own
  identifier. Tauri builds with `signingIdentity: "-"` and the scripts re-sign.
- Rejected: the local certificate as the first choice (the Keychain asks for the password after every build);
  re-adding each build's hash to the item (needs the password every time); the data-protection Keychain (needs a
  keychain-access-groups entitlement and a provisioning profile); storing the token outside the Keychain
  (ADR 0021).

## Consequences

- Grants survive rebuilds; the debug and release apps are granted once each. New builds read the token without a
  prompt; switching certificates asks once more.
- The certificate expires after a year; Xcode makes a new one, then the Keychain asks once.
- No notarization: a Development certificate is for this Mac, not for distribution.
- A running app is quit before its files are re-signed (re-signing can get it killed), and the reopen is
  retried (Launch Services may answer -600 right after a quit).
