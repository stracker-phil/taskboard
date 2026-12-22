//! The current place as the menus show it: the shown view's layout, checked in List, and the level's views
//! in Go.

use tauri::{AppHandle, Manager};

use crate::lists::{Kind, node};
use crate::state::AppState;
use crate::views::{Layout, list_views};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    /// The shown view's layout; none on a level without view tabs.
    pub layout: Option<Layout>,
    /// The level's views (id, name) in tab order.
    pub views: Vec<(i64, String)>,
    pub view_id: Option<i64>,
    /// The bookmarks show in the bar (`modes.json`).
    pub bookmarks_bar: bool,
}
/// The current place; empty when there is none or it can't be read.
pub async fn read(app: &AppHandle) -> Place {
    Place {
        bookmarks_bar: app.state::<AppState>().modes.get().bookmarks_bar,
        ..read_location(app).await
    }
}

async fn read_location(app: &AppHandle) -> Place {
    let state = app.state::<AppState>();
    let Ok(nav) = state.nav.current(&state.db).await else {
        return Place::default();
    };
    let Some(at) = nav.location else {
        return Place::default();
    };
    let read = state
        .db
        .read(move |conn| {
            // Bookmarks is one fixed page without view tabs.
            if node(conn, at.list_id)?.kind == Kind::Pinned {
                return Ok(Place::default());
            }
            let views = list_views(conn, at.list_id)?;
            Ok(Place {
                layout: views.iter().find(|v| v.id == at.view_id).map(|v| v.layout),
                views: views.into_iter().map(|v| (v.id, v.name)).collect(),
                view_id: Some(at.view_id),
                ..Place::default()
            })
        })
        .await;
    read.unwrap_or_else(|e: crate::error::AppError| {
        log::warn!("Couldn't read the place for the menus: {:?}", e.kind());
        Place::default()
    })
}
