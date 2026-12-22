//! Linking an issue to another one with “relates to”: Jira shows the link on both. A link to the issue itself or
//! to an issue it already links to is refused before anything is sent.

use super::{WriteOutcome, ensure_allowed, issue_key};
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::issues::linked_keys;
use crate::jira::capability::Capability;
use crate::store::settings::Settings;
use crate::sync::refetch_issue;
use crate::sync::source::Source;

/// Links the issue to the one with `other_key` in Jira, then fetches both issues that the cache holds again, so
/// each shows the link (Jira's answer carries no link).
pub async fn add_issue_link(
    db: &Db,
    source: &dyn Source,
    settings: &Settings,
    issue_id: String,
    other_key: String,
) -> AppResult<WriteOutcome> {
    ensure_allowed(settings, Capability::LinkIssues)?;
    let other_key = other_key.trim().to_uppercase();
    if !is_issue_key(&other_key) {
        return Err(AppError::InvalidInput(format!(
            "“{other_key}” isn't an issue key like NW-123"
        )));
    }
    let id = issue_id.clone();
    let wanted = other_key.clone();
    let (key, other_id, linked) = db
        .read(move |conn| {
            Ok((
                issue_key(conn, &id)?,
                cached_id(conn, &wanted)?,
                linked_keys(conn, &id)?,
            ))
        })
        .await?;
    if key == other_key {
        return Err(AppError::InvalidInput(
            "An issue can't be linked to itself".into(),
        ));
    }
    if linked.contains(&other_key) {
        return Err(AppError::InvalidInput(format!(
            "{key} is already linked to {other_key}"
        )));
    }
    let answer = source
        .add_issue_link(&issue_id, &other_key)
        .await
        .map_err(|e| match e {
            AppError::NotFound(_) => {
                AppError::NotFound(format!("Jira has no issue {other_key} that you can see"))
            }
            e => e,
        });
    let change = format!("Issue link: relates to {other_key}");
    super::sent::record(db, &issue_id, change, answer.as_ref().err()).await;
    answer?;
    // The link is in Jira: a failed fetch must not read as a failed link, or the owner sends it twice.
    if let Err(e) = refetch_issue(db, source, &issue_id, |_| Ok(())).await {
        log::info!(
            "Couldn't fetch issue {issue_id} again after linking it: {:?}",
            e.kind()
        );
    }
    if let Some(other_id) = other_id
        && let Err(e) = refetch_issue(db, source, &other_id, |_| Ok(())).await
    {
        log::info!(
            "Couldn't fetch the linked issue {other_id} again: {:?}",
            e.kind()
        );
    }
    Ok(WriteOutcome {
        done: format!("Linked {key} to {other_key}"),
        reverse: None,
    })
}

fn cached_id(conn: &rusqlite::Connection, key: &str) -> AppResult<Option<String>> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row("SELECT id FROM cache.issue WHERE key = ?1", [key], |row| {
            row.get(0)
        })
        .optional()?)
}

/// Jira's key shape, like `NW-123`: an uppercase project, a dash and digits.
fn is_issue_key(text: &str) -> bool {
    let Some((project, number)) = text.split_once('-') else {
        return false;
    };
    project.starts_with(|c: char| c.is_ascii_uppercase())
        && project
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
}
