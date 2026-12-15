//! Asks the GitHub CLI for a pull request's status (ADR 0061); Taskboard holds no GitHub token.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Duration;

use burrow_core::process::{Output, Run, RunError, find_tool};

use super::github::GithubPr;
use super::status::{GH_FIELDS, GhView, PrStatus, summarize};

/// Why a pull request has no status, worded for its row's tooltip.
pub type Problem = String;

pub type StatusAnswer<'a> = Pin<Box<dyn Future<Output = Result<PrStatus, Problem>> + Send + 'a>>;

/// Where pull request statuses come from: `gh` in the release build, demo statuses in the debug build.
pub trait StatusSource: Send + Sync {
    fn status<'a>(&'a self, pr: &'a GithubPr) -> StatusAnswer<'a>;
}

/// Homebrew's folders: an app opened from the Finder doesn't get the shell's `PATH`.
const GH_FOLDERS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
const MAX_REASON_CHARS: usize = 200;
const TIMEOUT: Duration = Duration::from_secs(20);
/// Far above a pull request's JSON.
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Default)]
pub struct GhCli;

impl StatusSource for GhCli {
    fn status<'a>(&'a self, pr: &'a GithubPr) -> StatusAnswer<'a> {
        Box::pin(async move {
            let gh = find_tool(&GH_FOLDERS.map(PathBuf::from), "gh")
                .ok_or_else(|| "The GitHub CLI (gh) isn't installed".to_owned())?;
            let view = pr_view(gh, pr);
            let ran = tokio::task::spawn_blocking(move || view.run())
                .await
                .map_err(|_| "gh failed".to_owned())?;
            parse(answer(ran)?.as_bytes())
        })
    }
}

/// gh's JSON as a status, refused without serde's message: it can quote a title.
fn parse(output: &[u8]) -> Result<PrStatus, Problem> {
    let view: GhView = serde_json::from_slice(output).map_err(|e| {
        format!(
            "gh answered something unexpected ({:?} at line {}, column {})",
            e.classify(),
            e.line(),
            e.column()
        )
    })?;
    Ok(summarize(view))
}

fn pr_view(gh: PathBuf, pr: &GithubPr) -> Run {
    Run::program(gh)
        .args([
            "pr",
            "view",
            &pr.number.to_string(),
            "--repo",
            &pr.repo_path(),
            "--json",
            GH_FIELDS,
        ])
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1")
        .timeout(TIMEOUT)
        .max_output(MAX_OUTPUT_BYTES)
}

/// gh's JSON, or why there is none.
fn answer(ran: Result<Output, RunError>) -> Result<String, Problem> {
    let output = ran.map_err(|e| match e {
        RunError::Spawn { source, .. } => format!("gh couldn't start: {source}"),
        RunError::Wait { source, .. } => format!("gh failed: {source}"),
        RunError::TimedOut { .. } => "gh took too long to answer".to_owned(),
    })?;
    // `Run` cuts the output at the cap; a cut answer would not parse.
    if output.stdout.len() >= MAX_OUTPUT_BYTES {
        return Err("gh answered more than expected".to_owned());
    }
    if output.success {
        Ok(output.stdout)
    } else {
        Err(problem(&output.stderr))
    }
}

/// gh's complaint as a short reason.
fn problem(stderr: &str) -> Problem {
    if stderr.contains("gh auth login") {
        return "The GitHub CLI isn't signed in (gh auth login)".into();
    }
    if stderr.contains("Could not resolve to a PullRequest") {
        return "GitHub has no such pull request".into();
    }
    if stderr.contains("Could not resolve to a Repository") {
        return "GitHub has no such repository, or gh can't see it".into();
    }
    let line = stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("gh failed");
    line.chars().take(MAX_REASON_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gh_asking_to_sign_in_says_it_is_not_signed_in() {
        assert_eq!(
            problem("To get started with GitHub CLI, please run:  gh auth login\n"),
            "The GitHub CLI isn't signed in (gh auth login)"
        );
    }

    #[test]
    fn a_missing_pull_request_or_repository_gets_its_own_reason() {
        for (stderr, expected) in [
            (
                "GraphQL: Could not resolve to a PullRequest with the number of 9. (repository.pullRequest)",
                "GitHub has no such pull request",
            ),
            (
                "GraphQL: Could not resolve to a Repository with the name 'example/shop'.",
                "GitHub has no such repository, or gh can't see it",
            ),
        ] {
            assert_eq!(problem(stderr), expected, "{stderr}");
        }
    }

    #[test]
    fn any_other_complaint_is_its_first_non_empty_line_trimmed() {
        assert_eq!(
            problem("\n   \n  connection reset by peer  \nsecond line\n"),
            "connection reset by peer"
        );
    }

    #[test]
    fn a_long_complaint_is_cut_at_two_hundred_characters() {
        let stderr = format!("{}\nnext", "x".repeat(300));

        assert_eq!(problem(&stderr), "x".repeat(200));
    }

    #[test]
    fn a_complaint_is_cut_by_characters_not_bytes() {
        let stderr = "ü".repeat(250);

        assert_eq!(problem(&stderr), "ü".repeat(200));
    }

    #[test]
    fn no_complaint_says_gh_failed() {
        for stderr in ["", "  \n\t\n"] {
            assert_eq!(problem(stderr), "gh failed", "{stderr:?}");
        }
    }

    #[test]
    fn malformed_or_mistyped_output_is_refused_without_quoting_the_title() {
        for output in [
            r#"{"title": "Secret demo title", "reviewRequests": "Secret demo title"}"#,
            r#"{"title": "Secret demo title", "isDraft": "Secret demo title"}"#,
            r#"{"title": "Secret demo title", "latestReviews": [{"state": 7}], "state": ["Secret demo title"]}"#,
            r#"{"title": "Secret demo title"#,
            r#"{"title": "Secret demo title" "state": "OPEN"}"#,
            r#"{"title": 42, "state": "OPEN"}"#,
            "",
        ] {
            let problem = parse(output.as_bytes())
                .err()
                .unwrap_or_else(|| panic!("{output} was accepted"));

            assert!(
                problem.starts_with("gh answered something unexpected ("),
                "{output}: {problem}"
            );
            assert!(
                !problem.contains("Secret demo title"),
                "{output}: {problem}"
            );
        }
    }

    fn output(success: bool, stdout: &str, stderr: &str) -> Output {
        Output {
            success,
            code: Some(if success { 0 } else { 1 }),
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
            combined: format!("{stdout}{stderr}"),
        }
    }

    #[test]
    fn a_run_that_could_not_start_says_why() {
        let ran = Err(RunError::Spawn {
            program: "gh".into(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory"),
        });

        assert_eq!(
            answer(ran),
            Err("gh couldn't start: No such file or directory".to_owned())
        );
    }

    #[test]
    fn a_run_that_could_not_be_waited_for_says_why() {
        let ran = Err(RunError::Wait {
            program: "gh".into(),
            source: std::io::Error::other("interrupted"),
        });

        assert_eq!(answer(ran), Err("gh failed: interrupted".to_owned()));
    }

    #[test]
    fn a_run_past_its_timeout_says_gh_took_too_long() {
        let ran = Err(RunError::TimedOut {
            program: "gh".into(),
            timeout: TIMEOUT,
            output: Box::new(output(false, "", "")),
        });

        assert_eq!(answer(ran), Err("gh took too long to answer".to_owned()));
    }

    #[test]
    fn a_successful_run_gives_its_stdout() {
        let stdout = "{\"state\":\"OPEN\"}";

        assert_eq!(answer(Ok(output(true, stdout, ""))), Ok(stdout.to_owned()));
    }

    #[test]
    fn a_failed_run_gives_the_reason_from_its_stderr() {
        let ran = Ok(output(
            false,
            "",
            "To get started with GitHub CLI, please run:  gh auth login\n",
        ));

        assert_eq!(
            answer(ran),
            Err("The GitHub CLI isn't signed in (gh auth login)".to_owned())
        );
    }

    #[test]
    fn stdout_at_the_cap_is_refused_and_one_byte_under_passes() {
        let at_cap = "x".repeat(MAX_OUTPUT_BYTES);
        let under_cap = "x".repeat(MAX_OUTPUT_BYTES - 1);

        assert_eq!(
            answer(Ok(output(true, &at_cap, ""))),
            Err("gh answered more than expected".to_owned())
        );
        assert_eq!(
            answer(Ok(output(true, &under_cap, ""))),
            Ok(under_cap.clone())
        );
    }
}
