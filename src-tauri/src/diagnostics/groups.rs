//! Builds the Settings → Status groups from facts the app gathers (`super`). Pure: no I/O.

use std::path::{Path, PathBuf};

use burrow_core::status::{StatusGroup, StatusRow, StatusTone};
use serde::Serialize;

use crate::connection::TokenExpiry;
use crate::sync::{Job, SyncState};

/// What `diagnostics_get` returns; its TS type is hand-written in `src/api/types.ts` (no ts-rs in Burrow).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Diagnostics {
    pub groups: Vec<StatusGroup>,
}

const CONNECTION_PAGE: &str = "app:settings:connection";

pub struct JiraFacts {
    pub site_url: String,
    pub email: String,
    /// From the last successful Test Connection.
    pub display_name: Option<String>,
    pub has_token: bool,
    pub expiry: TokenExpiry,
}

pub fn jira_group(facts: &JiraFacts) -> StatusGroup {
    use StatusTone::*;
    if facts.site_url.is_empty() {
        return StatusGroup::new(
            "Jira",
            vec![
                StatusRow::new("Site", "Not set up", Warning).offering(CONNECTION_PAGE, "Set Up…"),
            ],
        );
    }
    let account = match &facts.display_name {
        Some(name) => StatusRow::new("Account", format!("{name} ({})", facts.email), Ok),
        None => StatusRow::new(
            "Account",
            format!("{} · not tested yet", facts.email),
            Warning,
        )
        .offering(CONNECTION_PAGE, "Test…"),
    };
    let token = match (facts.has_token, facts.expiry) {
        (false, _) => StatusRow::new("API token", "Not in the Keychain", Error)
            .offering(CONNECTION_PAGE, "Add…"),
        (true, TokenExpiry::Expired) => {
            StatusRow::new("API token", "Expired", Error).offering(CONNECTION_PAGE, "Replace…")
        }
        (true, TokenExpiry::Soon { days: 0 }) => {
            StatusRow::new("API token", "Expires today", Warning)
                .offering(CONNECTION_PAGE, "Replace…")
        }
        (true, TokenExpiry::Soon { days }) => StatusRow::new(
            "API token",
            format!(
                "Expires in {days} {}",
                if days == 1 { "day" } else { "days" }
            ),
            Warning,
        )
        .offering(CONNECTION_PAGE, "Replace…"),
        (true, TokenExpiry::Fine) => StatusRow::new("API token", "In the Keychain", Ok),
    };
    StatusGroup::new(
        "Jira",
        vec![
            StatusRow::new("Site", facts.site_url.trim_end_matches('/'), Info),
            account,
            token,
        ],
    )
}

pub struct SyncFacts {
    pub state: SyncState,
    /// Local times, ready to show.
    pub last_ok: Option<String>,
    pub last_full: Option<String>,
    pub tracked: usize,
    pub cached: u32,
    pub cache: CacheFacts,
}

pub struct CacheFacts {
    pub bytes: u64,
}

pub fn sync_group(facts: &SyncFacts) -> StatusGroup {
    use StatusTone::*;
    let state =
        match &facts.state {
            SyncState::Idle { .. } => match &facts.last_ok {
                Some(at) => StatusRow::new("State", format!("Up to date · {at}"), Ok),
                None => StatusRow::new("State", "Not synced yet", Info)
                    .offering("sync:full", "Sync Now"),
            },
            SyncState::Running { job } => StatusRow::new("State", running(*job), Info),
            SyncState::Error { message, .. } => {
                StatusRow::new("State", message.clone(), Error).offering("sync:refresh", "Retry")
            }
            SyncState::Offline { .. } => StatusRow::new("State", "Offline; retrying", Warning)
                .offering("sync:refresh", "Retry"),
            SyncState::Paused { message } => {
                StatusRow::new("State", message.clone(), Error).offering(CONNECTION_PAGE, "Fix…")
            }
        };
    let projects = match facts.tracked {
        0 => StatusRow::new("Projects", "None tracked", Warning)
            .offering("app:settings:projects", "Choose…"),
        1 => StatusRow::new("Projects", "1 tracked", Info),
        n => StatusRow::new("Projects", format!("{n} tracked"), Info),
    };
    let last_full = StatusRow::new(
        "Last full sync",
        facts.last_full.clone().unwrap_or_else(|| "Never".into()),
        Info,
    )
    .offering("sync:full", "Full Sync");
    let cached = StatusRow::new("Cached issues", facts.cached.to_string(), Info);
    StatusGroup::new(
        "Sync",
        vec![state, projects, last_full, cached, cache_row(&facts.cache)],
    )
}

fn cache_row(cache: &CacheFacts) -> StatusRow {
    StatusRow::new(
        "Jira data",
        format!("In memory · {}", megabytes(cache.bytes)),
        StatusTone::Info,
    )
}

/// "0.4 MB", "12.5 MB".
fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

fn running(job: Job) -> &'static str {
    match job {
        Job::Full => "Running a full sync",
        Job::Delta => "Fetching changes",
        Job::Reconcile => "Checking for deleted issues",
    }
}

pub struct LocalFacts {
    pub data_dir: FoundPath,
    pub log_dir: FoundPath,
    /// The binary `taskboard` CLI calls run.
    pub cli_path: FoundPath,
    /// Paths under it show as `~/…`.
    pub home: Option<PathBuf>,
    pub version: String,
    /// Where a broken `settings.json` was moved at launch.
    pub settings_moved_aside: Option<PathBuf>,
    /// Where a broken `keybindings.json` was moved at launch.
    pub keybindings_moved_aside: Option<PathBuf>,
}

/// A path the app looked up, or why the lookup failed (shown in its place).
pub type FoundPath = Result<PathBuf, String>;

fn path_row(label: &str, path: &FoundPath, home: Option<&Path>) -> StatusRow {
    match path {
        Ok(path) => StatusRow::path(label, path, home),
        Err(reason) => StatusRow::new(label, reason.clone(), StatusTone::Info),
    }
}

pub fn local_group(facts: &LocalFacts) -> StatusGroup {
    let home = facts.home.as_deref();
    StatusGroup::new(
        "This Mac",
        vec![
            StatusRow::new("Version", facts.version.clone(), StatusTone::Info),
            path_row("Data folder", &facts.data_dir, home).offering("app:data", "Show"),
            path_row("Log folder", &facts.log_dir, home).offering("app:logs", "Show"),
            path_row("Command-line tool", &facts.cli_path, home),
        ]
        .into_iter()
        .chain(facts.settings_moved_aside.as_deref().map(|to| {
            reset_row(
                "Settings",
                "The settings file couldn't be read, so Taskboard started from the defaults.",
                to,
            )
        }))
        .chain(facts.keybindings_moved_aside.as_deref().map(|to| {
            reset_row(
                "Shortcuts",
                "The shortcuts file couldn't be read, so every key is back to its default.",
                to,
            )
        }))
        .collect(),
    )
}

/// A file moved aside at launch: what started over, and where the old copy is kept.
fn reset_row(label: &str, what_happened: &str, moved_to: &Path) -> StatusRow {
    let kept_as = moved_to
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    StatusRow::new(label, "Reset at launch", StatusTone::Warning)
        .describing(format!(
            "{what_happened} The old file is kept in the data folder as {kept_as}."
        ))
        .offering("app:data", "Show")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;

    fn jira(overrides: impl FnOnce(&mut JiraFacts)) -> JiraFacts {
        let mut facts = JiraFacts {
            site_url: "https://example.atlassian.net".into(),
            email: "sam@example.com".into(),
            display_name: Some("Sam Example".into()),
            has_token: true,
            expiry: TokenExpiry::Fine,
        };
        overrides(&mut facts);
        facts
    }

    fn sync(overrides: impl FnOnce(&mut SyncFacts)) -> SyncFacts {
        let mut facts = SyncFacts {
            state: SyncState::Idle {
                last_ok: Some("2026-03-02T09:00:00Z".into()),
            },
            last_ok: Some("09:00".into()),
            last_full: Some("Mon 09:00".into()),
            tracked: 2,
            cached: 120,
            cache: CacheFacts { bytes: 12_500_000 },
        };
        overrides(&mut facts);
        facts
    }

    fn expected(
        label: &str,
        value: &str,
        tone: StatusTone,
        offer: Option<(&str, &str)>,
    ) -> StatusRow {
        let row = StatusRow::new(label, value, tone);
        match offer {
            Some((command, button)) => row.offering(command, button),
            None => row,
        }
    }

    fn local_facts(
        data_dir: FoundPath,
        log_dir: FoundPath,
        cli_path: FoundPath,
        home: Option<&str>,
    ) -> LocalFacts {
        LocalFacts {
            data_dir,
            log_dir,
            cli_path,
            home: home.map(PathBuf::from),
            version: "1.2.3".into(),
            settings_moved_aside: None,
            keybindings_moved_aside: None,
        }
    }

    fn found(path: &str) -> FoundPath {
        Ok(PathBuf::from(path))
    }

    fn state_row(state: SyncState, last_ok: Option<&str>) -> StatusRow {
        let facts = sync(|f| {
            f.state = state;
            f.last_ok = last_ok.map(Into::into);
        });
        sync_group(&facts).rows.remove(0)
    }

    #[test]
    fn an_empty_site_gives_a_single_not_set_up_row_offering_setup() {
        let group = jira_group(&jira(|f| f.site_url.clear()));

        assert_eq!(group.title, "Jira");
        assert_eq!(
            group.rows,
            [expected(
                "Site",
                "Not set up",
                StatusTone::Warning,
                Some((CONNECTION_PAGE, "Set Up…"))
            )]
        );
    }

    #[test]
    fn the_site_value_drops_a_trailing_slash() {
        for (site, shown) in [
            (
                "https://example.atlassian.net/",
                "https://example.atlassian.net",
            ),
            (
                "https://example.atlassian.net",
                "https://example.atlassian.net",
            ),
        ] {
            let group = jira_group(&jira(|f| f.site_url = site.into()));
            assert_eq!(
                group.rows[0],
                expected("Site", shown, StatusTone::Info, None),
                "{site}"
            );
        }
    }

    #[test]
    fn a_tested_account_shows_name_and_email_as_ok() {
        let group = jira_group(&jira(|_| {}));

        assert_eq!(
            group.rows[1],
            expected(
                "Account",
                "Sam Example (sam@example.com)",
                StatusTone::Ok,
                None
            )
        );
    }

    #[test]
    fn an_untested_account_warns_and_offers_a_test() {
        let group = jira_group(&jira(|f| f.display_name = None));

        assert_eq!(
            group.rows[1],
            expected(
                "Account",
                "sam@example.com · not tested yet",
                StatusTone::Warning,
                Some((CONNECTION_PAGE, "Test…"))
            )
        );
    }

    #[test]
    fn the_token_row_reflects_presence_and_expiry() {
        use StatusTone::*;
        let replace = Some((CONNECTION_PAGE, "Replace…"));
        let cases = [
            (
                false,
                TokenExpiry::Fine,
                "Not in the Keychain",
                Error,
                Some((CONNECTION_PAGE, "Add…")),
            ),
            (
                false,
                TokenExpiry::Expired,
                "Not in the Keychain",
                Error,
                Some((CONNECTION_PAGE, "Add…")),
            ),
            (true, TokenExpiry::Expired, "Expired", Error, replace),
            (
                true,
                TokenExpiry::Soon { days: 0 },
                "Expires today",
                Warning,
                replace,
            ),
            (
                true,
                TokenExpiry::Soon { days: 1 },
                "Expires in 1 day",
                Warning,
                replace,
            ),
            (
                true,
                TokenExpiry::Soon { days: 5 },
                "Expires in 5 days",
                Warning,
                replace,
            ),
            (true, TokenExpiry::Fine, "In the Keychain", Ok, None),
        ];
        for (has_token, expiry, value, tone, offer) in cases {
            let group = jira_group(&jira(|f| {
                f.has_token = has_token;
                f.expiry = expiry;
            }));
            assert_eq!(
                group.rows[2],
                expected("API token", value, tone, offer),
                "{has_token} {expiry:?}"
            );
        }
    }

    #[test]
    fn an_idle_sync_with_a_last_success_is_up_to_date() {
        let row = state_row(SyncState::Idle { last_ok: None }, Some("09:00"));

        assert_eq!(
            row,
            expected("State", "Up to date · 09:00", StatusTone::Ok, None)
        );
    }

    #[test]
    fn an_idle_sync_without_a_success_offers_to_sync_now() {
        let row = state_row(SyncState::Idle { last_ok: None }, None);

        assert_eq!(
            row,
            expected(
                "State",
                "Not synced yet",
                StatusTone::Info,
                Some(("sync:full", "Sync Now"))
            )
        );
    }

    #[test]
    fn a_running_job_is_described_by_its_kind() {
        for (job, value) in [
            (Job::Full, "Running a full sync"),
            (Job::Delta, "Fetching changes"),
            (Job::Reconcile, "Checking for deleted issues"),
        ] {
            let row = state_row(SyncState::Running { job }, None);
            assert_eq!(
                row,
                expected("State", value, StatusTone::Info, None),
                "{value}"
            );
        }
    }

    #[test]
    fn a_failed_sync_shows_its_message_and_offers_a_retry() {
        let row = state_row(
            SyncState::Error {
                kind: ErrorKind::Internal,
                message: "Jira answered with an unexpected page".into(),
                since: "2026-03-02T09:00:00.000Z".into(),
                retry_at: "2026-03-02T09:01:00.000Z".into(),
                last_ok: None,
            },
            None,
        );

        assert_eq!(
            row,
            expected(
                "State",
                "Jira answered with an unexpected page",
                StatusTone::Error,
                Some(("sync:refresh", "Retry"))
            )
        );
    }

    #[test]
    fn an_offline_sync_warns_and_offers_a_retry() {
        let row = state_row(
            SyncState::Offline {
                since: "2026-03-02T09:00:00Z".into(),
                retry_at: "2026-03-02T09:01:00Z".into(),
                last_ok: Some("2026-03-02T08:00:00Z".into()),
            },
            None,
        );

        assert_eq!(
            row,
            expected(
                "State",
                "Offline; retrying",
                StatusTone::Warning,
                Some(("sync:refresh", "Retry"))
            )
        );
    }

    #[test]
    fn a_paused_sync_is_an_error_pointing_at_the_connection_page() {
        let row = state_row(
            SyncState::Paused {
                message: "Jira refused the API token".into(),
            },
            None,
        );

        assert_eq!(
            row,
            expected(
                "State",
                "Jira refused the API token",
                StatusTone::Error,
                Some((CONNECTION_PAGE, "Fix…"))
            )
        );
    }

    #[test]
    fn the_projects_row_counts_tracked_projects() {
        use StatusTone::*;
        let cases = [
            (
                0,
                "None tracked",
                Warning,
                Some(("app:settings:projects", "Choose…")),
            ),
            (1, "1 tracked", Info, None),
            (3, "3 tracked", Info, None),
        ];
        for (tracked, value, tone, offer) in cases {
            let group = sync_group(&sync(|f| f.tracked = tracked));
            assert_eq!(
                group.rows[1],
                expected("Projects", value, tone, offer),
                "{tracked}"
            );
        }
    }

    #[test]
    fn the_last_full_sync_reads_never_when_unknown_and_always_offers_a_full_sync() {
        for (last_full, value) in [(None, "Never"), (Some("Mon 09:00"), "Mon 09:00")] {
            let group = sync_group(&sync(|f| f.last_full = last_full.map(Into::into)));
            assert_eq!(
                group.rows[2],
                expected(
                    "Last full sync",
                    value,
                    StatusTone::Info,
                    Some(("sync:full", "Full Sync"))
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn the_cached_issue_count_is_shown_as_text() {
        let group = sync_group(&sync(|f| f.cached = 1234));

        assert_eq!(group.title, "Sync");
        assert_eq!(group.rows.len(), 5);
        assert_eq!(
            group.rows[3],
            expected("Cached issues", "1234", StatusTone::Info, None)
        );
    }

    #[test]
    fn the_jira_data_row_is_last_shows_the_memory_size_in_decimal_megabytes_and_has_no_button() {
        for (bytes, shown) in [
            (0, "In memory · 0.0 MB"),
            (400_000, "In memory · 0.4 MB"),
            (12_500_000, "In memory · 12.5 MB"),
            (1_234_000_000, "In memory · 1234.0 MB"),
        ] {
            let group = sync_group(&sync(|f| f.cache.bytes = bytes));
            assert_eq!(group.rows.len(), 5);
            assert_eq!(
                group.rows.last().unwrap(),
                &expected("Jira data", shown, StatusTone::Info, None),
                "{bytes}"
            );
        }
    }

    #[test]
    fn the_local_group_lists_four_rows_with_show_commands_for_the_folders() {
        let group = local_group(&local_facts(
            found("/Volumes/Demo/Taskboard"),
            found("/Volumes/Demo/Logs/Taskboard"),
            found("/Applications/Taskboard.app/Contents/MacOS/taskboard"),
            Some("/Users/example"),
        ));

        assert_eq!(group.title, "This Mac");
        assert_eq!(
            group.rows,
            [
                expected("Version", "1.2.3", StatusTone::Info, None),
                expected(
                    "Data folder",
                    "/Volumes/Demo/Taskboard",
                    StatusTone::Info,
                    Some(("app:data", "Show"))
                ),
                expected(
                    "Log folder",
                    "/Volumes/Demo/Logs/Taskboard",
                    StatusTone::Info,
                    Some(("app:logs", "Show"))
                ),
                expected(
                    "Command-line tool",
                    "/Applications/Taskboard.app/Contents/MacOS/taskboard",
                    StatusTone::Info,
                    None
                ),
            ]
        );
    }

    #[test]
    fn a_reset_settings_file_adds_a_warning_row_naming_the_kept_file_only() {
        let mut facts = local_facts(
            found("/Users/demo/Library/Application Support/x"),
            found("/Users/demo/Library/Logs/x"),
            found("/Applications/Taskboard.app/Contents/MacOS/taskboard"),
            Some("/Users/demo"),
        );
        assert!(
            local_group(&facts)
                .rows
                .iter()
                .all(|row| row.label != "Settings")
        );

        facts.settings_moved_aside = Some(PathBuf::from(
            "/Users/demo/Library/Application Support/x/settings.json.20260301-090000.corrupt",
        ));
        let group = local_group(&facts);
        let row = group
            .rows
            .iter()
            .find(|row| row.label == "Settings")
            .expect("a Settings row");

        assert_eq!(row.value, "Reset at launch");
        assert_eq!(row.tone, StatusTone::Warning);
        assert_eq!(row.command.as_deref(), Some("app:data"));
        assert_eq!(row.command_label.as_deref(), Some("Show"));
        let description = row.description.as_deref().unwrap();
        assert!(description.contains("settings.json.20260301-090000.corrupt"));
        assert!(!description.contains("/Users/demo"), "{description}");
    }

    #[test]
    fn a_reset_shortcuts_file_adds_a_warning_row_naming_the_kept_file() {
        let mut facts = local_facts(
            found("/Users/demo/Library/Application Support/x"),
            found("/Users/demo/Library/Logs/x"),
            found("/Applications/Taskboard.app/Contents/MacOS/taskboard"),
            Some("/Users/demo"),
        );
        assert!(
            local_group(&facts)
                .rows
                .iter()
                .all(|row| row.label != "Shortcuts")
        );

        facts.keybindings_moved_aside = Some(PathBuf::from(
            "/Users/demo/Library/Application Support/x/keybindings.json.20260301-090000.corrupt",
        ));
        let group = local_group(&facts);
        let row = group
            .rows
            .iter()
            .find(|row| row.label == "Shortcuts")
            .expect("a Shortcuts row");

        assert_eq!(row.value, "Reset at launch");
        assert_eq!(row.tone, StatusTone::Warning);
        assert_eq!(row.command.as_deref(), Some("app:data"));
        assert_eq!(row.command_label.as_deref(), Some("Show"));
        assert_eq!(
            row.description.as_deref(),
            Some(
                "The shortcuts file couldn't be read, so every key is back to its default. \
                 The old file is kept in the data folder as keybindings.json.20260301-090000.corrupt."
            )
        );
        assert!(group.rows.iter().all(|row| row.label != "Settings"));
    }

    #[test]
    fn a_shortened_path_shows_short_and_copies_the_full_path() {
        let group = local_group(&local_facts(
            found("/Users/example/Library/Application Support/Taskboard"),
            found("/Users/example/Library/Logs/Taskboard"),
            found("/Applications/Taskboard.app/Contents/MacOS/taskboard"),
            Some("/Users/example"),
        ));

        let copied: Vec<(&str, &str, Option<&str>)> = group
            .rows
            .iter()
            .map(|r| (r.label.as_str(), r.value.as_str(), r.copy_text.as_deref()))
            .collect();
        assert_eq!(
            copied,
            [
                ("Version", "1.2.3", None),
                (
                    "Data folder",
                    "~/Library/Application Support/Taskboard",
                    Some("/Users/example/Library/Application Support/Taskboard")
                ),
                (
                    "Log folder",
                    "~/Library/Logs/Taskboard",
                    Some("/Users/example/Library/Logs/Taskboard")
                ),
                (
                    "Command-line tool",
                    "/Applications/Taskboard.app/Contents/MacOS/taskboard",
                    None
                ),
            ]
        );
    }

    #[test]
    fn other_groups_have_rows_without_copy_text() {
        let groups = [jira_group(&jira(|_| {})), sync_group(&sync(|_| {}))];

        for group in groups {
            assert!(
                group.rows.iter().all(|r| r.copy_text.is_none()),
                "{}",
                group.title
            );
        }
    }

    #[test]
    fn a_failed_path_lookup_shows_its_reason_without_copy_text() {
        let group = local_group(&local_facts(
            Err("No data folder".into()),
            found("/Users/example/Library/Logs/Taskboard"),
            Err("Not found".into()),
            Some("/Users/example"),
        ));

        let rows: Vec<(&str, &str, Option<&str>, Option<&str>)> = group
            .rows
            .iter()
            .map(|r| {
                (
                    r.label.as_str(),
                    r.value.as_str(),
                    r.copy_text.as_deref(),
                    r.command.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                ("Version", "1.2.3", None, None),
                ("Data folder", "No data folder", None, Some("app:data")),
                (
                    "Log folder",
                    "~/Library/Logs/Taskboard",
                    Some("/Users/example/Library/Logs/Taskboard"),
                    Some("app:logs")
                ),
                ("Command-line tool", "Not found", None, None),
            ]
        );
    }

    #[test]
    fn diagnostics_serialize_with_camel_case_fields_and_lowercase_tones() {
        let diagnostics = Diagnostics {
            groups: vec![StatusGroup::new(
                "Jira",
                vec![
                    StatusRow::new("Site", "Not set up", StatusTone::Warning)
                        .offering("sync:full", "Sync Now"),
                ],
            )],
        };

        assert_eq!(
            serde_json::to_value(&diagnostics).unwrap(),
            serde_json::json!({
                "groups": [{
                    "title": "Jira",
                    "rows": [{
                        "label": "Site",
                        "value": "Not set up",
                        "tone": "warning",
                        "command": "sync:full",
                        "commandLabel": "Sync Now"
                    }]
                }]
            })
        );
    }
}
