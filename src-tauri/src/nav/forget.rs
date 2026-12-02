//! Forgetting what `nav.json` and `places.json` kept for deleted lists and views: ids are reused.

use rusqlite::Connection;

use super::NavStore;
use crate::db::Db;
use crate::error::{AppError, AppResult};
use crate::store::places::PlaceStore;

impl NavStore {
    /// Drops the last views, expanded Spaces and closed tabs pointing at a `(list id, view id)` not in `existing`.
    pub async fn forget_deleted(&self, existing: Vec<(i64, i64)>) -> AppResult<()> {
        self.store
            .update_async(move |saved| {
                let has = |list_id: i64, view_id: i64| existing.contains(&(list_id, view_id));
                saved.last_views.retain(|list_id, view_id| {
                    list_id.parse().is_ok_and(|list_id| has(list_id, *view_id))
                });
                saved
                    .expanded
                    .retain(|id| existing.iter().any(|(list_id, _)| list_id == id));
                saved.closed.retain(|at| has(at.list_id, at.view_id));
            })
            .await
            .map_err(AppError::from)
    }
}

/// Forgets what `nav.json` and `places.json` kept for deleted lists and views; the delete stands if a save fails.
pub async fn forget_deleted(db: &Db, nav: &NavStore, places: &PlaceStore) {
    let existing = match db.read(view_locations).await {
        Ok(existing) => existing,
        Err(e) => {
            log::warn!("Couldn't read the views after a delete: {:?}", e.kind());
            return;
        }
    };
    if let Err(e) = nav.forget_deleted(existing.clone()).await {
        log::warn!("nav.json keeps the deleted places: {:?}", e.kind());
    }
    if let Err(e) = places.forget_deleted(existing).await {
        log::warn!("places.json keeps the deleted places: {:?}", e.kind());
    }
}

fn view_locations(conn: &Connection) -> AppResult<Vec<(i64, i64)>> {
    let mut statement = conn.prepare("SELECT list_id, id FROM view")?;
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}
