//! The Tauri commands of the Connection and Sync settings pages.

use chrono::{Local, NaiveDate};
use tauri::{AppHandle, State};

use super::{ConnectionInput, ConnectionTest, ConnectionView, ProjectRow, ScopeView};
use crate::error::{AppError, AppResult};
use crate::events::announce_settings;
use crate::notify::rules::resettle;
use crate::state::AppState;
use crate::store::settings::SyncSettings;
use crate::sync::{Job, SyncEngine};

fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// The changes Jira doesn't allow in some tracked projects, asked once per project.
#[tauri::command]
pub async fn connection_change_permissions(
    state: State<'_, AppState>,
) -> AppResult<Vec<super::permissions::ChangeNotAllowed>> {
    let client = state.jira.client(&state.settings.get().connection)?;
    let keys = super::projects::tracked_keys(&state.db).await?;
    let client = &client;
    let granted = crate::jira::ask_all(keys, |key| async move {
        let have = client.my_permissions(&key).await?;
        Ok((key, have))
    })
    .await?;
    Ok(super::permissions::not_allowed(&granted))
}

/// What Taskboard is asking Jira right now; `jira_activity` announces every change.
#[tauri::command]
pub fn jira_activity(state: State<'_, AppState>) -> crate::jira::JiraActivity {
    state.jira.in_flight().activity()
}

/// On the blocking pool: whether a token is saved can ask the Keychain.
#[tauri::command]
pub async fn connection_get(state: State<'_, AppState>) -> AppResult<ConnectionView> {
    let (settings, jira) = (state.settings.clone(), state.jira.clone());
    tokio::task::spawn_blocking(move || super::view(&settings, &jira, today()))
        .await
        .map_err(|_| AppError::Internal("The connection couldn't be read".into()))
}

/// `token` is stored in the Keychain and never returned.
#[tauri::command]
pub async fn connection_save(
    app: AppHandle,
    state: State<'_, AppState>,
    sync: State<'_, SyncEngine>,
    input: ConnectionInput,
    token: Option<String>,
) -> AppResult<ConnectionView> {
    let account = state.settings.get().connection.account_id;
    let saved = super::save(&state.settings, &state.jira, input, token, today()).await?;
    state.offers.clear();
    sync.connection_changed();
    announce_settings(&app, &state.settings.get());
    settle_for_account(&state, account).await?;
    log::info!("Jira connection saved");
    Ok(saved)
}

#[tauri::command]
pub async fn connection_test(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<ConnectionTest> {
    let account = state.settings.get().connection.account_id;
    let tested = super::test(&state.settings, &state.jira).await;
    // Even a failed test may have found the cloud id.
    announce_settings(&app, &state.settings.get());
    settle_for_account(&state, account).await?;
    tested
}

/// Another connected account changes which recorded changes are about "me".
async fn settle_for_account(state: &AppState, before: Option<String>) -> AppResult<()> {
    let settings = state.settings.get();
    if settings.connection.account_id == before {
        return Ok(());
    }
    resettle(&state.db, &settings).await
}

#[tauri::command]
pub async fn projects_list(state: State<'_, AppState>) -> AppResult<Vec<ProjectRow>> {
    super::list_projects(&state.db).await
}

#[tauri::command]
pub async fn projects_refresh(state: State<'_, AppState>) -> AppResult<Vec<ProjectRow>> {
    let client = state.jira.client(&state.settings.get().connection)?;
    super::refresh_projects(&state.db, &client).await
}

#[tauri::command]
pub async fn project_track(
    state: State<'_, AppState>,
    sync: State<'_, SyncEngine>,
    project_id: String,
    tracked: bool,
) -> AppResult<()> {
    if tracked && let Ok(client) = state.jira.client(&state.settings.get().connection) {
        // Without the versions the Space just has no Release list.
        if let Err(e) = super::fetch_versions(&state.db, &client, project_id.clone()).await {
            log::warn!("Couldn't fetch the project's versions: {:?}", e.kind());
        }
    }
    super::track_project(&state.db, project_id, tracked).await?;
    // A change sync only fetches what changed; a project tracked (again) needs all its issues.
    if tracked {
        sync.queue(Job::Full);
    }
    Ok(())
}

#[tauri::command]
pub async fn scope_get(state: State<'_, AppState>) -> AppResult<ScopeView> {
    super::scope_view(&state.db, &state.settings.get().sync).await
}

/// Jira's messages come back as an `invalid_jql` error.
#[tauri::command]
pub async fn scope_validate(state: State<'_, AppState>, jql: String) -> AppResult<()> {
    let client = state.jira.client(&state.settings.get().connection)?;
    super::validate_scope(&client, &jql).await
}

/// `jql: null` goes back to the default scope.
#[tauri::command]
pub async fn scope_save(
    app: AppHandle,
    state: State<'_, AppState>,
    jql: Option<String>,
) -> AppResult<ScopeView> {
    let client = state.jira.client(&state.settings.get().connection).ok();
    let sync = super::save_scope(&state.settings, client.as_deref(), jql).await?;
    announce_settings(&app, &state.settings.get());
    super::scope_view(&state.db, &sync).await
}

/// Saves the sync settings. A newly excluded type leaves the cache at once; a type taken back fetches everything
/// again.
#[tauri::command]
pub async fn sync_save(
    app: AppHandle,
    state: State<'_, AppState>,
    engine: State<'_, SyncEngine>,
    sync: SyncSettings,
) -> AppResult<SyncSettings> {
    let before = state.settings.get().sync.excluded_types;
    let saved = super::save_intervals(&state.settings, sync).await?;
    announce_settings(&app, &state.settings.get());
    let types_came_back =
        super::apply_excluded_types(&state.db, &before, &saved.excluded_types).await?;
    if types_came_back {
        engine.queue(Job::Full);
    }
    Ok(saved)
}

/// The issue types Settings → Sync offers to leave out: those of the cached issues and those left out already.
#[tauri::command]
pub async fn sync_issue_types(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    let excluded = state.settings.get().sync.excluded_types;
    state
        .db
        .read(move |conn| super::issue_types(conn, &excluded))
        .await
}

/// Drops the Jira mirror and fetches everything again. The owner's setup stays.
#[tauri::command]
pub async fn cache_reset(
    state: State<'_, AppState>,
    engine: State<'_, SyncEngine>,
) -> AppResult<()> {
    state.db.reset_cache().await?;
    log::info!("Cache reset");
    engine.queue(Job::Full);
    Ok(())
}
