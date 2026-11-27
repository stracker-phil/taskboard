//! Creating, naming, ordering and ending pins. A target has at most one active pin; pinning it again replaces its
//! duration and reason and keeps its name and place.

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::duration::{PinDuration, expires_at};
use crate::activity;
use crate::db::{Changes, Db, LocalPart};
use crate::error::{AppError, AppResult};
use crate::lists::Viewer;
use crate::time::format_utc;

/// A pin (alias `p`) that hasn't been unpinned and hasn't run out at the time bound to `now_param`.
pub fn active(now_param: &str) -> String {
    format!("p.unpinned_at IS NULL AND (p.expires_at IS NULL OR p.expires_at > {now_param})")
}

/// The longest reason kept; the rest is cut.
const REASON_MAX: usize = 200;
/// The longest own name kept.
const TITLE_MAX: usize = 120;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub enum PinKind {
    Issue,
    Comment,
    FilterList,
    View,
}

impl PinKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Issue => "issue",
            Self::Comment => "comment",
            Self::FilterList => "filter_list",
            Self::View => "view",
        }
    }
}

fn normalize_reason(text: Option<String>) -> Option<String> {
    let text = text?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty()).then(|| text.chars().take(REASON_MAX).collect())
}

fn active_pin(conn: &Connection, kind: PinKind, target: &str, now: &str) -> AppResult<Option<i64>> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT p.id FROM pin p WHERE p.target_kind = ?2 AND p.target_id = ?3 AND {}",
                active("?1")
            ),
            params![now, kind.as_str(), target],
            |r| r.get(0),
        )
        .optional()?)
}

fn target_exists(conn: &Connection, kind: PinKind, target: &str) -> AppResult<bool> {
    let sql = match kind {
        PinKind::Issue => "SELECT EXISTS (SELECT 1 FROM cache.issue WHERE id = ?1)",
        PinKind::Comment => "SELECT EXISTS (SELECT 1 FROM cache.comment WHERE id = ?1)",
        PinKind::FilterList => {
            "SELECT EXISTS (SELECT 1 FROM filter_list WHERE CAST(id AS TEXT) = ?1)"
        }
        PinKind::View => "SELECT EXISTS (SELECT 1 FROM view WHERE CAST(id AS TEXT) = ?1)",
    };
    Ok(conn.query_row(sql, [target], |r| r.get(0))?)
}

fn pin(
    conn: &Connection,
    changes: &mut Changes,
    viewer: &Viewer,
    kind: PinKind,
    target: &str,
    duration: PinDuration,
    reason: Option<String>,
) -> AppResult<()> {
    if !target_exists(conn, kind, target)? {
        return Err(AppError::NotFound(format!(
            "Nothing to bookmark: {} {target}",
            kind.as_str()
        )));
    }
    let now = format_utc(viewer.now);
    let expires = expires_at(duration, viewer.now, viewer.tz()).map(format_utc);
    match active_pin(conn, kind, target, &now)? {
        Some(id) => conn.execute(
            "UPDATE pin SET reason = ?2, expires_at = ?3 WHERE id = ?1",
            params![id, normalize_reason(reason), expires],
        )?,
        // A new bookmark goes last.
        None => conn.execute(
            "INSERT INTO pin (target_kind, target_id, reason, expires_at, created_at, position)
             VALUES (?1, ?2, ?3, ?4, ?5, (SELECT COALESCE(MAX(position), -1) + 1 FROM pin))",
            params![
                kind.as_str(),
                target,
                normalize_reason(reason),
                expires,
                now
            ],
        )?,
    };
    changes.local_changed(LocalPart::Pins);
    if kind == PinKind::Issue {
        activity::stamp_interaction(conn, changes, target, viewer.now)?;
    }
    Ok(())
}

fn unpin(conn: &Connection, changes: &mut Changes, id: i64, now: DateTime<Utc>) -> AppResult<()> {
    let issue: Option<String> = conn
        .query_row(
            "SELECT target_id FROM pin WHERE id = ?1 AND target_kind = ?2",
            params![id, PinKind::Issue.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    let ended = conn.execute(
        &format!(
            "UPDATE pin AS p SET unpinned_at = ?1 WHERE p.id = ?2 AND {}",
            active("?1")
        ),
        params![format_utc(now), id],
    )?;
    if ended > 0 {
        changes.local_changed(LocalPart::Pins);
        if let Some(issue) = issue {
            activity::stamp_interaction(conn, changes, &issue, now)?;
        }
    }
    Ok(())
}

/// Drops the bookmarks of filter lists and views that no longer exist. Called where one is deleted: ids of deleted
/// rows are given out again, and a bookmark left behind would point at whatever gets the id next.
pub fn forget_deleted_targets(conn: &Connection, changes: &mut Changes) -> AppResult<()> {
    let forgotten = conn.execute(
        "DELETE FROM pin
         WHERE (target_kind = 'filter_list'
                AND NOT EXISTS (SELECT 1 FROM filter_list WHERE CAST(id AS TEXT) = pin.target_id))
            OR (target_kind = 'view'
                AND NOT EXISTS (SELECT 1 FROM view WHERE CAST(id AS TEXT) = pin.target_id))",
        [],
    )?;
    if forgotten > 0 {
        changes.local_changed(LocalPart::Pins);
    }
    Ok(())
}

pub async fn pin_create(
    db: &Db,
    viewer: Viewer,
    kind: PinKind,
    target: String,
    duration: PinDuration,
    reason: Option<String>,
) -> AppResult<()> {
    db.write(move |tx, changes| pin(tx, changes, &viewer, kind, &target, duration, reason))
        .await
}

/// Names the bookmark; a blank name goes back to the item's own.
pub async fn pin_rename(db: &Db, id: i64, title: Option<String>) -> AppResult<()> {
    let title = title
        .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|t| !t.is_empty())
        .map(|t| t.chars().take(TITLE_MAX).collect::<String>());
    db.write(move |tx, changes| {
        if tx.execute(
            "UPDATE pin SET title = ?2 WHERE id = ?1",
            params![id, title],
        )? == 0
        {
            return Err(AppError::NotFound(format!("Bookmark {id} doesn't exist")));
        }
        changes.local_changed(LocalPart::Pins);
        Ok(())
    })
    .await
}

/// Puts the active bookmark before another one, or last without one; the active bookmarks are numbered again.
pub async fn pin_move(db: &Db, viewer: Viewer, id: i64, before: Option<i64>) -> AppResult<()> {
    db.write(move |tx, changes| {
        let now = format_utc(viewer.now);
        let mut query = tx.prepare(&format!(
            "SELECT p.id FROM pin p WHERE {} ORDER BY p.position, p.id",
            active("?1")
        ))?;
        let mut order: Vec<i64> = query
            .query_map([&now], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        let Some(from) = order.iter().position(|&p| p == id) else {
            return Err(AppError::NotFound(format!("Bookmark {id} isn't active")));
        };
        order.remove(from);
        let to = match before {
            Some(other) => order
                .iter()
                .position(|&p| p == other)
                .ok_or_else(|| AppError::NotFound(format!("Bookmark {other} isn't active")))?,
            None => order.len(),
        };
        order.insert(to, id);
        for (position, pin) in order.iter().enumerate() {
            tx.execute(
                "UPDATE pin SET position = ?2 WHERE id = ?1",
                params![pin, position as i64],
            )?;
        }
        changes.local_changed(LocalPart::Pins);
        Ok(())
    })
    .await
}

/// Ends the pin now; it moves to Recently unpinned.
pub async fn pin_remove(db: &Db, viewer: Viewer, id: i64) -> AppResult<()> {
    db.write(move |tx, changes| unpin(tx, changes, id, viewer.now))
        .await
}

/// Unpins the issue if it is pinned, otherwise pins it for `duration` (the owner's default).
pub async fn pin_toggle_issue(
    db: &Db,
    viewer: Viewer,
    id: String,
    duration: PinDuration,
) -> AppResult<()> {
    db.write(move |tx, changes| {
        let now = format_utc(viewer.now);
        match active_pin(tx, PinKind::Issue, &id, &now)? {
            Some(pin_id) => unpin(tx, changes, pin_id, viewer.now),
            None => pin(tx, changes, &viewer, PinKind::Issue, &id, duration, None),
        }
    })
    .await
}
