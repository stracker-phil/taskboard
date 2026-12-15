# Architecture decision records

Each record (`NNNN-<slug>.md`, Nygard format: Status, Context, Decision, Consequences; start from
[0000-template.md](0000-template.md)) explains why, in at most a page; the docs pages explain how.

- One record per decision, always the current one. When a decision changes or gains an exception, update its
  record: the old choice moves to Rejected with the reason it was left, and Status gains a dated line saying
  what changed. The number stays; the title follows the decision. A new record is only for a new topic.
- Status is dated. The Decision names the alternatives it rejected.
- No record is superseded, amended or deprecated. The chains of earlier records were folded on 2026-12-03:
  each topic kept one number, the folded numbers are gone, and references point to the kept record.

Records taken from the family catalog (the `burrow` plugin's `app-blueprint` skill) say so under Status, with
the slug; they state the decision as it holds for Taskboard. The numbers in this table are Taskboard's.

| No. | Title | Status |
|---|---|---|
| [0001](0001-rust-owns-the-logic.md) | Rust owns the logic, React only renders | Accepted (2026-10-28) |
| [0002](0002-ipc-in-api-files.md) | IPC only through `api.ts` files | Accepted (2026-10-28) |
| [0003](0003-errors-as-kinds.md) | Errors cross IPC as `{kind, message}` | Accepted (2026-10-28) |
| [0004](0004-generated-ipc-types.md) | TypeScript IPC types are generated from Rust with ts-rs | Accepted (2026-10-28) |
| [0005](0005-panic-unwind.md) | Keep `panic = "unwind"` | Accepted (2026-10-28) |
| [0006](0006-test-doubles-behind-test-util.md) | Test doubles and the demo seed ship behind a `test-util` feature | Accepted (2026-10-28) |
| [0007](0007-color-palettes.md) | Color palettes are complete token sets; no color literal outside a palette | Accepted (2026-10-28) |
| [0008](0008-cli-asks-the-running-app.md) | The CLI is a second process that asks the running app over the socket | Accepted (2026-10-28) |
| [0011](0011-debug-build-is-a-separate-app-with-demo-data.md) | The debug build is a separate app with demo data | Accepted (2026-10-28) |
| [0012](0012-commands-live-in-rust.md) | Commands live in Rust | Accepted (2026-10-28) |
| [0014](0014-small-feature-modules.md) | Small feature modules with narrow seams | Accepted (2026-10-28) |
| [0016](0016-closing-the-window-keeps-the-app-running.md) | Closing the window keeps the app running | Accepted (2026-10-28) |
| [0017](0017-the-main-window-follows-the-taskboard-mockup.md) | The main window follows the Taskboard mockup; the rest of the look is the family's native one | Accepted (2026-10-28), updated (2026-12-03) |
| [0018](0018-reads-go-through-tanstack-query.md) | Reads go through TanStack Query, invalidated by events | Accepted (2026-10-28) |
| [0019](0019-two-sqlite-files-through-rusqlite.md) | Two SQLite databases through rusqlite: the owner's setup in a file, the Jira cache in memory | Accepted (2026-10-28), updated (2026-12-03) |
| [0020](0020-jira-site-and-atlassian-gateway-are-the-hosts.md) | The app talks only to listed hosts: the configured Jira site and api.atlassian.com | Accepted (2026-10-28), updated (2026-12-03) |
| [0021](0021-the-token-lives-in-the-keychain-through-secrets-rs.md) | The API token lives in the Keychain through `secrets.rs`; the debug build keeps a demo token in memory | Accepted (2026-10-28), updated (2026-12-03) |
| [0022](0022-the-debug-build-syncs-from-a-built-in-fake-jira.md) | The debug build syncs from a built-in fake Jira | Accepted (2026-10-28) |
| [0023](0023-one-sync-task-full-sync-per-project-changes-by-diffing.md) | One sync task; the full sync runs per tracked project; changes are recorded by diffing | Accepted (2026-10-28) |
| [0024](0024-filters-run-locally-in-sql.md) | Filters run locally in SQL | Accepted (2026-10-28), updated (2026-12-03) |
| [0025](0025-all-jira-traffic-goes-through-one-allowlisted-gateway.md) | All Jira traffic goes through one allowlisted gateway | Accepted (2026-10-28) |
| [0029](0029-issues-come-from-a-source-jira-is-the-first.md) | Issues come from a source; Jira is the first | Accepted (2026-10-29) |
| [0030](0030-a-space-carries-its-own-settings.md) | A Space carries its own settings | Accepted (2026-10-29), updated (2026-12-03) |
| [0031](0031-issue-history-comes-from-the-changelog-on-demand.md) | Issue history comes from the changelog, on demand | Accepted (2026-10-29) |
| [0032](0032-avatars-come-from-atlassians-avatar-host-through-rust.md) | Avatars come from Atlassian's avatar host, through Rust | Accepted (2026-10-29) |
| [0034](0034-menus-are-drawn-in-the-page.md) | Menus are drawn in the page | Accepted (2026-10-29), updated (2026-12-03) |
| [0035](0035-attachments-preview-in-quick-look.md) | Attachments preview in Quick Look and download to the owner's folders on request | Accepted (2026-10-29), updated (2026-12-03) |
| [0036](0036-rich-text-renders-from-adf-not-renderedfields.md) | Rich text renders from ADF in Rust and is sanitised in the page; nothing remote | Accepted (2026-10-29), updated (2026-12-03) |
| [0038](0038-filter-changes-are-drafts-until-the-view-is-saved.md) | Views hold their own filter; filter changes are drafts until the view is saved | Accepted (2026-10-29), updated (2026-12-03) |
| [0040](0040-subtasks-are-the-children-of-a-views-results.md) | Views choose how subtasks show; subtasks are the children of a view's results | Accepted (2026-10-29), updated (2026-12-03) |
| [0041](0041-an-issues-big-texts-live-beside-its-row.md) | An issue's big texts live beside its row | Accepted (2026-10-30) |
| [0042](0042-inline-images-load-through-an-app-scheme.md) | Inline images come from issue attachments through an app scheme | Accepted (2026-10-30), updated (2026-12-03) |
| [0043](0043-the-palette-runs-the-menus.md) | The palette runs the menus | Accepted (2026-10-30) |
| [0044](0044-writes-show-at-once-and-settle-after-jira.md) | Writes show at once and settle after Jira | Accepted (2026-10-31) |
| [0047](0047-the-bookmarks-bar-is-an-opt-in-top-bar.md) | The bookmarks bar is an opt-in top bar | Accepted (2026-11-01), updated (2026-12-03) |
| [0048](0048-every-change-sent-to-jira-is-recorded-locally.md) | Every change sent to Jira is recorded locally | Accepted (2026-11-01) |
| [0049](0049-hardened-runtime-strict-csp-and-no-navigation.md) | Hardened runtime, strict CSP and no navigation | Accepted (2026-11-01) |
| [0050](0050-tabs-in-the-main-window.md) | Tabs in the main window, owned by Rust's NavStore | Accepted (2026-11-02) |
| [0051](0051-each-views-me-mode-has-its-own-rules.md) | Me mode is a set of rules; each view saves its own | Accepted (2026-11-01), updated (2026-12-03) |
| [0052](0052-back-and-forward-live-in-each-tabs-nav.md) | Back and Forward live in each tab's nav | Accepted (2026-11-02) |
| [0053](0053-builds-are-signed-with-an-apple-development-certificate.md) | Builds are signed with an Apple Development certificate, a local one as the fallback | Accepted (2026-11-03), updated (2026-12-03) |
| [0055](0055-status-styles-are-chosen-app-wide-a-space-overrides.md) | Status styles are chosen app-wide; a Space overrides them | Accepted (2026-11-10) |
| [0056](0056-custom-fields-are-opted-in-app-wide-a-space-opts-out.md) | Custom fields are opted in app-wide; a Space opts out | Accepted (2026-11-10) |
| [0058](0058-own-changes-are-not-news.md) | The owner's own changes aren't news | Accepted (2026-11-10) |
| [0059](0059-the-inbox-lists-unread-issues.md) | Unread issues are listed in one inbox | Accepted (2026-11-10), updated (2026-12-03) |
| [0060](0060-a-status-bar-under-the-panel.md) | A status bar under the content panel | Accepted (2026-11-11), updated (2026-12-03) |
| [0061](0061-pull-request-status-comes-from-the-gh-cli.md) | Pull request status comes from the GitHub CLI | Accepted (2026-11-11), updated (2026-12-03) |
| [0063](0063-comments-are-written-in-markdown.md) | Comments are written in Markdown | Accepted (2026-11-11) |
| [0064](0064-comment-mentions-come-from-the-space-team.md) | Comment mentions come from the Space's team | Accepted (2026-11-11) |
| [0065](0065-a-major-version-needs-the-owners-approval.md) | Every release build gets a new version; a major one needs the owner's approval | Accepted (2026-11-11), updated (2026-12-03) |
| [0066](0066-jira-data-lives-in-memory-only.md) | Jira data lives in memory only; no issue text on disk | Accepted (2026-11-12), updated (2026-12-03) |
| [0067](0067-every-count-is-what-its-list-shows.md) | Every count is what its list shows | Accepted (2026-11-12), updated (2026-12-03) |
| [0068](0068-notification-settings-decide-what-counts.md) | Notification settings decide what counts | Accepted (2026-11-12) |
| [0069](0069-changes-by-automations-can-be-ignored.md) | Changes by automations can be ignored | Accepted (2026-11-12) |
| [0070](0070-daybook-reaches-taskboard-through-its-cli-and-links.md) | Daybook reaches Taskboard through its CLI and links | Accepted (2026-11-12) |
| [0071](0071-the-settings-search-finds-every-row.md) | The Settings search finds every row | Accepted (2026-11-12) |
| [0072](0072-a-taken-key-is-reassigned-after-asking.md) | A taken key is reassigned after asking; the menu's keys stay fixed for now | Accepted (2026-11-12) |
| [0073](0073-the-accent-follows-the-family-system-or-nine-hues.md) | Appearance is Automatic, Light or Dark, one palette each, with an accent: System or nine hues | Accepted (2026-11-12), updated (2026-12-03) |
| [0074](0074-the-owners-days-come-from-rust.md) | The owner's days come from Rust; the page formats with Intl | Accepted (2026-11-12) |
| [0076](0076-issue-links-always-relate.md) | Issue links always “relate”; keys in comments become links | Accepted (2026-11-18) |
| [0077](0077-shared-code-comes-from-burrow.md) | Shared code comes from Burrow at a pinned tag | Accepted (2026-12-02), updated (2026-12-02) |
| [0078](0078-a-usage-log-records-what-the-owner-does.md) | A usage log records what the owner does | Accepted (2026-12-15) |

Open: integrations with Daybook and TimeTracker.
