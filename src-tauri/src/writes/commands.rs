//! The Tauri commands that change Jira.

use tauri::State;

use super::{
    Assignees, BulkOutcome, BulkStatus, Change, DropOutcome, DropTargets, IssueChange, Priorities,
    TransitionOption, ViewGroup, WriteOutcome,
};
use crate::error::AppResult;
use crate::state::AppState;
use crate::views::GroupBy;
use crate::views::rows::{Person, Priority};

#[tauri::command]
pub async fn issue_write(
    state: State<'_, AppState>,
    id: String,
    change: Change,
) -> AppResult<WriteOutcome> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::apply(
        &state.db,
        source.as_ref(),
        &state.offers,
        &settings,
        id,
        change,
    )
    .await
}

/// Assigns the issue to me, or unassigns it when it is mine.
#[tauri::command]
pub async fn issue_toggle_mine(state: State<'_, AppState>, id: String) -> AppResult<WriteOutcome> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::toggle_mine(&state.db, source.as_ref(), &state.offers, &settings, id).await
}

/// The moves Jira offers from the issue's status.
#[tauri::command]
pub async fn issue_transitions(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Vec<TransitionOption>> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::transitions(&state.db, source.as_ref(), &state.offers, id).await
}

/// The priorities Jira offers for the issue.
#[tauri::command]
pub async fn issue_priorities(state: State<'_, AppState>, id: String) -> AppResult<Priorities> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::priorities(&state.db, source.as_ref(), &state.offers, id).await
}

/// Adds a comment, typed as plain text.
#[tauri::command]
pub async fn issue_comment(
    state: State<'_, AppState>,
    id: String,
    text: String,
) -> AppResult<WriteOutcome> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::add_comment(&state.db, source.as_ref(), &settings, id, text).await
}

/// Adds a web link; without a title the link is named after its pull request or address.
#[tauri::command]
pub async fn issue_add_web_link(
    state: State<'_, AppState>,
    id: String,
    url: String,
    title: Option<String>,
) -> AppResult<WriteOutcome> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::add_web_link(&state.db, source.as_ref(), &settings, id, url, title).await
}

/// Links the issue to the one with the typed key (“relates to”).
#[tauri::command]
pub async fn issue_add_issue_link(
    state: State<'_, AppState>,
    id: String,
    key: String,
) -> AppResult<WriteOutcome> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::add_issue_link(&state.db, source.as_ref(), &settings, id, key).await
}

/// The groups of a view grouped by `group_by` that may take the dragged issue.
#[tauri::command]
pub async fn issue_drop_targets(
    state: State<'_, AppState>,
    id: String,
    group_by: GroupBy,
    from_key: String,
    groups: Vec<ViewGroup>,
) -> AppResult<DropTargets> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    let found = super::drop_targets(
        &state.db,
        source.as_ref(),
        &state.offers,
        &settings,
        id,
        group_by,
    )
    .await?;
    Ok(super::arrange(found, &from_key, &groups))
}

/// Moves the issue into the group `key` of a view grouped by `group_by`.
#[tauri::command]
pub async fn issue_drop(
    state: State<'_, AppState>,
    id: String,
    group_by: GroupBy,
    key: String,
) -> AppResult<DropOutcome> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::drop_on(
        &state.db,
        source.as_ref(),
        &state.offers,
        &settings,
        id,
        group_by,
        key,
    )
    .await
}

/// Whom a comment on the issue may mention.
#[tauri::command]
pub async fn issue_mentionable(state: State<'_, AppState>, id: String) -> AppResult<Vec<Person>> {
    let me = crate::team::Me::of(&state.settings.get().connection);
    super::mentionable(&state.db, id, me).await
}

/// Who the issue may be assigned to.
#[tauri::command]
pub async fn issue_assignees(state: State<'_, AppState>, id: String) -> AppResult<Assignees> {
    let me = crate::team::Me::of(&state.settings.get().connection);
    super::assignees(&state.db, id, me).await
}

/// The statuses every picked issue can be moved to, each with the moves that get the issues there.
#[tauri::command]
pub async fn issues_bulk_statuses(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<Vec<BulkStatus>> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::bulk_statuses(&state.db, source.as_ref(), &state.offers, ids).await
}

/// The priorities every picked issue's edit screen offers.
#[tauri::command]
pub async fn issues_bulk_priorities(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<Vec<Priority>> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::bulk_priorities(&state.db, source.as_ref(), &state.offers, ids).await
}

/// Who may be assigned all the picked issues.
#[tauri::command]
pub async fn issues_bulk_assignees(
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<Vec<Person>> {
    super::bulk_assignees(&state.db, &state.settings.get(), ids).await
}

/// Sends the changes one after another; `what` and `total` word the toast.
#[tauri::command]
pub async fn issues_write_many(
    state: State<'_, AppState>,
    changes: Vec<IssueChange>,
    what: String,
    total: usize,
) -> AppResult<BulkOutcome> {
    let settings = state.settings.get();
    let source = crate::sync::source_for(&state.jira, &settings.connection)?;
    super::apply_many(
        &state.db,
        source.as_ref(),
        &state.offers,
        &settings,
        changes,
        what,
        total,
    )
    .await
}
