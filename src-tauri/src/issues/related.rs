//! The issues around one issue: its children (an epic's issues or a task's subtasks) and its links.

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::changes::UNSEEN;
use crate::db::Db;
use crate::error::AppResult;
use crate::lists::Viewer;
use crate::status_style::{Style, Styles};
use crate::views::rows::{self, Person};

/// One issue as the Child issues and Links sections list it.
#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct RelatedIssue {
    /// None for a linked issue the cache doesn't hold.
    pub id: Option<String>,
    pub key: String,
    pub summary: String,
    pub style: Style,
    pub issue_type: String,
    pub assignee: Option<Person>,
    /// Has changes the owner hasn't seen.
    pub changed: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Children {
    /// Not done yet, by status then key.
    pub open: Vec<RelatedIssue>,
    pub done: Vec<RelatedIssue>,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct IssueLink {
    /// Jira's words for this side of the link ("blocks", "is blocked by").
    pub relation: String,
    pub issue: RelatedIssue,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[ts(export, export_to = "src/api/types.gen.ts")]
#[serde(rename_all = "camelCase")]
pub struct Related {
    pub children: Children,
    pub links: Vec<IssueLink>,
}

pub async fn issue_related(db: &Db, viewer: Viewer, id: String) -> AppResult<Related> {
    db.read(move |conn| {
        let me = viewer.me.as_deref();
        Ok(Related {
            children: children(conn, &id, me)?,
            links: links(conn, &id, me)?,
        })
    })
    .await
}

/// The related issues matching `condition`, each with whether it has unseen changes.
fn related_sql(condition: &str) -> String {
    format!(
        "SELECT i.id, i.key, i.summary, i.status_id, COALESCE(st.name, ''), i.status_category,
            i.issue_type, i.assignee_id, u.name, {UNSEEN}, i.project_id
        FROM cache.issue i
        LEFT JOIN cache.status st ON st.id = i.status_id
        LEFT JOIN cache.user u ON u.account_id = i.assignee_id
        WHERE {condition}"
    )
}

fn related_from(
    r: &rusqlite::Row,
    styles: &Styles,
    me: Option<&str>,
) -> rusqlite::Result<RelatedIssue> {
    let status_id: String = r.get(3)?;
    let status_name: String = r.get(4)?;
    let category: String = r.get(5)?;
    let assignee: Option<String> = r.get(7)?;
    let name: Option<String> = r.get(8)?;
    Ok(RelatedIssue {
        id: Some(r.get(0)?),
        key: r.get(1)?,
        summary: r.get(2)?,
        style: styles.of(
            &r.get::<_, String>(10)?,
            &status_id,
            &category,
            &status_name,
        ),
        issue_type: r.get(6)?,
        assignee: assignee.map(|a| rows::person(&a, name.as_deref().unwrap_or(&a), me)),
        changed: r.get(9)?,
    })
}

fn children(conn: &Connection, id: &str, me: Option<&str>) -> AppResult<Children> {
    let styles = Styles::load(conn)?;
    let mut query = conn.prepare(&related_sql("i.parent_id = ?1 AND i.gone = 0"))?;
    let all = query
        .query_map([id], |r| related_from(r, &styles, me))?
        .collect::<Result<Vec<_>, _>>()?;
    let (mut done, mut open): (Vec<_>, Vec<_>) =
        all.into_iter().partition(|c| c.style == Style::Done);
    open.sort_by(|a, b| {
        a.style
            .cmp(&b.style)
            .then_with(|| key_number(&a.key).cmp(&key_number(&b.key)))
    });
    done.sort_by_key(|c| key_number(&c.key));
    Ok(Children { open, done })
}

fn key_number(key: &str) -> u64 {
    key.rsplit_once('-')
        .and_then(|(_, n)| n.parse().ok())
        .unwrap_or(u64::MAX)
}

/// The keys of the issues the cached issue links to, either way.
pub fn linked_keys(conn: &Connection, id: &str) -> AppResult<Vec<String>> {
    let raw = raw_issue(conn, id)?;
    Ok(link_sides(&raw)
        .into_iter()
        .map(|(_, key, _)| key.to_ascii_uppercase())
        .collect())
}

fn raw_issue(conn: &Connection, id: &str) -> AppResult<Value> {
    let raw: Option<String> = conn
        .query_row(
            "SELECT raw FROM cache.issue_body WHERE issue_id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(raw
        .and_then(|r| serde_json::from_str(&r).ok())
        .unwrap_or(Value::Null))
}

/// Each link's other issue, its key and this side's words ("blocks").
fn link_sides(raw: &Value) -> Vec<(&Value, &str, &str)> {
    raw["fields"]["issuelinks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|link| {
            let (side, words) = if link["outwardIssue"].is_object() {
                (&link["outwardIssue"], &link["type"]["outward"])
            } else {
                (&link["inwardIssue"], &link["type"]["inward"])
            };
            Some((side, side["key"].as_str()?, words.as_str()?))
        })
        .collect()
}

/// From the issue's raw `issuelinks`; a linked issue the cache holds shows its cached status.
fn links(conn: &Connection, id: &str, me: Option<&str>) -> AppResult<Vec<IssueLink>> {
    let raw = raw_issue(conn, id)?;
    let sides = link_sides(&raw);
    let keys: Vec<&str> = sides.iter().map(|(_, key, _)| *key).collect();
    let cached = related_by_keys(conn, &keys, me)?;
    let styles = Styles::load(conn)?;
    let links = sides
        .into_iter()
        .map(|(side, key, relation)| IssueLink {
            relation: relation.to_string(),
            issue: cached
                .get(&key.to_ascii_uppercase())
                .cloned()
                .unwrap_or_else(|| uncached(side, key, &styles)),
        })
        .collect();
    Ok(links)
}

/// A linked issue the cache doesn't hold, as the link describes it.
fn uncached(side: &Value, key: &str, styles: &Styles) -> RelatedIssue {
    let fields = &side["fields"];
    let status = &fields["status"];
    RelatedIssue {
        id: None,
        key: key.to_string(),
        summary: fields["summary"].as_str().unwrap_or_default().to_string(),
        style: styles.app_of(
            status["id"].as_str().unwrap_or_default(),
            status["statusCategory"]["key"].as_str().unwrap_or_default(),
            status["name"].as_str().unwrap_or_default(),
        ),
        issue_type: fields["issuetype"]["name"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        assignee: None,
        changed: false,
    }
}

/// The cached live issues with these keys, by key in capitals; one query for all of them.
fn related_by_keys(
    conn: &Connection,
    keys: &[&str],
    me: Option<&str>,
) -> AppResult<HashMap<String, RelatedIssue>> {
    if keys.is_empty() {
        return Ok(HashMap::new());
    }
    let styles = Styles::load(conn)?;
    let mut query = conn.prepare(&related_sql(
        "i.key COLLATE NOCASE IN (SELECT value FROM json_each(?1)) AND i.gone = 0",
    ))?;
    let found = query.query_map([serde_json::to_string(keys)?], |r| {
        related_from(r, &styles, me)
    })?;
    let mut by_key = HashMap::new();
    for issue in found {
        let issue = issue?;
        by_key.insert(issue.key.to_ascii_uppercase(), issue);
    }
    Ok(by_key)
}
