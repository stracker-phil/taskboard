//! The Tauri commands of the sidebar tree.

use chrono::Utc;
use tauri::State;

use super::{FilterOptions, ListConditions, SidebarTree, SpaceUpdate, Viewer};
use crate::error::AppResult;
use crate::filter::{Filter, Op, parse_keys};
use crate::look::Accent;
use crate::state::AppState;

fn viewer(state: &AppState) -> Viewer {
    Viewer::of(&state.settings.get().connection, Utc::now())
}

#[tauri::command]
pub async fn sidebar_tree(state: State<'_, AppState>) -> AppResult<SidebarTree> {
    super::sidebar_tree(&state.db, viewer(&state)).await
}

/// `parent_id`: a Space's node, or Everything's for a list under Home. Returns the new list's id.
#[tauri::command]
pub async fn list_create(
    state: State<'_, AppState>,
    parent_id: i64,
    name: String,
    filter: Option<Filter>,
) -> AppResult<i64> {
    super::list_create(&state.db, viewer(&state), parent_id, name, filter).await
}

#[tauri::command]
pub async fn list_rename(state: State<'_, AppState>, id: i64, name: String) -> AppResult<()> {
    super::list_rename(&state.db, id, name).await
}

/// The filter list's icon and tile color; no icon is the folder, no color shows it plain.
#[tauri::command]
pub async fn list_set_look(
    state: State<'_, AppState>,
    id: i64,
    icon: Option<String>,
    color: Option<String>,
) -> AppResult<()> {
    super::list_set_look(&state.db, id, icon, color).await
}

#[tauri::command]
pub async fn list_duplicate(state: State<'_, AppState>, id: i64) -> AppResult<i64> {
    super::list_duplicate(&state.db, id).await
}

#[tauri::command]
pub async fn list_delete(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    super::list_delete(&state.db, id).await?;
    crate::nav::forget_deleted(&state.db, &state.nav, &state.places).await;
    Ok(())
}

#[tauri::command]
pub async fn list_move(state: State<'_, AppState>, id: i64, position: i64) -> AppResult<()> {
    super::list_move(&state.db, id, position).await
}

#[tauri::command]
pub async fn list_set_filter(state: State<'_, AppState>, id: i64, filter: Filter) -> AppResult<()> {
    super::list_set_filter(&state.db, viewer(&state), id, filter).await
}

#[tauri::command]
pub async fn list_set_window(
    state: State<'_, AppState>,
    id: i64,
    op: Op,
    count: u32,
) -> AppResult<()> {
    super::list_set_window(&state.db, id, op, count).await
}

#[tauri::command]
pub async fn list_match_count(
    state: State<'_, AppState>,
    id: i64,
    filter: Filter,
    me: bool,
) -> AppResult<i64> {
    super::list_match_count(&state.db, viewer(&state), id, filter, me).await
}

/// Issue keys as typed into a key condition, checked and in the form conditions store them.
#[tauri::command]
pub fn filter_parse_keys(text: String) -> AppResult<Vec<String>> {
    parse_keys(&text)
}

#[tauri::command]
pub async fn space_move(
    state: State<'_, AppState>,
    project_id: String,
    position: i64,
) -> AppResult<()> {
    super::space_move(&state.db, project_id, position).await
}

#[tauri::command]
pub async fn space_update(
    state: State<'_, AppState>,
    project_id: String,
    update: SpaceUpdate,
) -> AppResult<()> {
    super::space_update(&state.db, project_id, update).await
}

/// A Space's own accent color; none follows the app's.
#[tauri::command]
pub async fn space_set_accent(
    state: State<'_, AppState>,
    project_id: String,
    accent: Option<Accent>,
) -> AppResult<()> {
    super::space_set_accent(&state.db, project_id, accent).await
}

/// A level's locked and own conditions, and a view's own ones, for the Filter popover.
#[tauri::command]
pub async fn list_conditions(
    state: State<'_, AppState>,
    id: i64,
    view_id: Option<i64>,
) -> AppResult<ListConditions> {
    super::list_conditions(&state.db, id, view_id).await
}

/// The fields and values the Filter popover offers on a level.
#[tauri::command]
pub async fn filter_options(state: State<'_, AppState>, list_id: i64) -> AppResult<FilterOptions> {
    super::filter_options(&state.db, list_id).await
}
