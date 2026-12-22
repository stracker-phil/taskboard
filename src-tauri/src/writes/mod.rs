//! Changes Taskboard makes in the tracker; the rules are in `docs/writes.md`.

mod assign;
mod bulk;
pub mod commands;
mod comment;
mod drop;
mod issue_link;
mod offers;
mod pending;
mod priority;
pub mod sent;
mod title;
mod transition;
mod web_link;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use assign::{Assignees, assignees, toggle_mine};
pub use bulk::{
    BulkOutcome, BulkStatus, IssueChange, apply_many, bulk_assignees, bulk_priorities,
    bulk_statuses,
};
pub use comment::{MAX_COMMENT_CHARS, add_comment, mentionable};
pub use drop::{DropOutcome, DropTarget, DropTargets, ViewGroup, arrange, drop_on, drop_targets};
pub use issue_link::add_issue_link;
pub use offers::Offers;
pub use pending::{forget_all, overlay};
pub use priority::{Priorities, priorities};
pub use transition::{TransitionOption, transitions};
pub use web_link::add_web_link;

use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::jira::capability::Capability;
use crate::store::settings::Settings;
use crate::sync::refetch_issue;
use crate::sync::source::Source;
use crate::sync::users::remember_user;
use crate::team::Me;

/// A change to one issue, as the page asks for it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Change {
    /// Assigns the issue to the account, or unassigns it (`None`).
    Assign { account_id: Option<String> },
    /// Moves the issue along a workflow transition (`issue_transitions`).
    Transition { transition_id: String },
    /// Sets the issue's priority to one its edit screen offers.
    Priority { name: String },
    /// Renames the issue.
    Title { text: String },
}

/// What a write did, for the page's toast.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct WriteOutcome {
    /// "Assigned NW-1042 to you".
    pub done: String,
    /// The opposite change, when there is one.
    pub reverse: Option<Reverse>,
}

/// A second change that sets the field back: a new write in the tracker's history, not an undo.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Reverse {
    /// "Change back to Jamie Doe", "Change back to In Progress".
    pub label: String,
    pub change: Change,
}

/// A field a write may hold back from the sync (`cache.pending_write.field`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Assignee,
    Status,
    Priority,
    Title,
}

impl Field {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Assignee => "assignee",
            Self::Status => "status",
            Self::Priority => "priority",
            Self::Title => "title",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "assignee" => Some(Self::Assignee),
            "status" => Some(Self::Status),
            "priority" => Some(Self::Priority),
            "title" => Some(Self::Title),
            _ => None,
        }
    }
}

/// Who the connected account is; writes need it.
fn me_of(settings: &Settings) -> AppResult<Me> {
    Me::of(&settings.connection).ok_or_else(|| {
        AppError::NotConnected(
            "Test the connection in Settings first, so Taskboard knows who you are".into(),
        )
    })
}

/// Sends the change while changes to Jira are allowed.
pub async fn apply(
    db: &Db,
    source: &dyn Source,
    offers: &Offers,
    settings: &Settings,
    issue_id: String,
    change: Change,
) -> AppResult<WriteOutcome> {
    ensure_allowed(settings, change.capability())?;
    let id = issue_id.clone();
    let is_transition = matches!(change, Change::Transition { .. });
    let outcome = match change {
        Change::Assign { account_id } => {
            assign::assign(db, source, me_of(settings)?, issue_id, account_id).await
        }
        Change::Transition { transition_id } => {
            transition::transition(db, source, offers, issue_id, transition_id).await
        }
        Change::Priority { name } => {
            priority::set_priority(db, source, offers, issue_id, name).await
        }
        Change::Title { text } => title::set_title(db, source, issue_id, text).await,
    };
    // A successful move already asked for the moves from its new status, for its reverse.
    if outcome.is_err() || !is_transition {
        offers.forget_issue(&id);
    }
    outcome
}

/// Changes to Jira are on, and this kind of change isn't switched off.
fn ensure_allowed(settings: &Settings, capability: Capability) -> AppResult<()> {
    if !settings.behaviour.allow_jira_changes {
        return Err(AppError::InvalidInput(
            "Changes to Jira are off. Turn them on in Settings → Connection.".into(),
        ));
    }
    if settings.behaviour.disabled_changes.contains(&capability) {
        return Err(AppError::InvalidInput(format!(
            "“{}” is switched off in Settings → Connection.",
            capability.label()
        )));
    }
    Ok(())
}

impl Change {
    pub fn capability(&self) -> Capability {
        match self {
            Self::Assign { .. } => Capability::Assign,
            Self::Transition { .. } => Capability::ChangeStatus,
            Self::Priority { .. } => Capability::ChangePriority,
            Self::Title { .. } => Capability::ChangeTitle,
        }
    }
}

/// Sends the write once and records it as `change`; a failure puts the old value back, a success fetches the
/// issue again and settles.
async fn send<Fut>(
    db: &Db,
    source: &dyn Source,
    issue_id: &str,
    field: Field,
    change: String,
    write: Fut,
) -> AppResult<()>
where
    Fut: std::future::Future<Output = AppResult<()>>,
{
    let id = issue_id.to_string();
    let answer = write.await;
    sent::record(db, issue_id, change, answer.as_ref().err()).await;
    if let Err(e) = answer {
        return Err(refused(db, id, field, e).await);
    }
    let settle_id = id.clone();
    let refetched = refetch_issue(db, source, &id, move |tx| {
        pending::settle(tx, &settle_id, field)
    })
    .await;
    if let Err(e) = refetched {
        // The change is in Jira; the next sync brings the rest.
        log::info!(
            "Issue {id} wasn't fetched again after a change: {:?}",
            e.kind()
        );
        db.write(move |tx, _| pending::settle(tx, &id, field))
            .await?;
    }
    Ok(())
}

/// Puts the old value back and hands on Jira's refusal.
async fn refused(db: &Db, id: String, field: Field, error: AppError) -> AppError {
    log::info!(
        "Jira refused a change of {} on issue {id}: {:?}",
        field.as_str(),
        error.kind()
    );
    let rolled_back = db
        .write(move |tx, changes| {
            pending::roll_back(tx, &id, field)?;
            changes.issue_changed(&id);
            Ok(())
        })
        .await;
    match rolled_back {
        Ok(()) => error,
        Err(e) => e,
    }
}

/// What beginning a write found.
enum Begun<T> {
    /// Nothing to send; what the toast says instead.
    AlreadyThere(String),
    Sent(T),
}

fn issue_key(conn: &Connection, id: &str) -> AppResult<String> {
    conn.query_row(
        "SELECT key FROM cache.issue WHERE id = ?1 AND gone = 0",
        [id],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("The issue isn't in the cache".into()))
}

/// The Jira project the issue belongs to, which is its Space.
fn issue_project(conn: &Connection, id: &str) -> AppResult<String> {
    conn.query_row(
        "SELECT project_id FROM cache.issue WHERE id = ?1 AND gone = 0",
        [id],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::NotFound("The issue isn't in the cache".into()))
}

/// Rows name the assignee from `cache.user`, which may not know the connected account yet.
fn remember_me(conn: &Connection, me: &Me) -> AppResult<()> {
    remember_user(conn, &me.account_id, &me.name)
}
