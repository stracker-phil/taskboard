//! A link in Jira text that points at an issue Taskboard holds (`<site>/browse/NW-123`), so the page can open the
//! issue in place of the browser.

use rusqlite::OptionalExtension;
use url::Url;

use crate::db::Db;
use crate::error::AppResult;

/// The cached issue's id the link browses to on the connected site; `None` for any other link.
pub async fn issue_at_link(db: &Db, site_url: &str, href: &str) -> AppResult<Option<String>> {
    let Some(key) = browsed_key(site_url, href) else {
        return Ok(None);
    };
    db.read(move |conn| {
        Ok(conn
            .query_row("SELECT id FROM cache.issue WHERE key = ?1", [&key], |row| {
                row.get(0)
            })
            .optional()?)
    })
    .await
}

/// The key of a `<site>/browse/<key>` link on the site's host; a query or fragment after it is fine.
fn browsed_key(site_url: &str, href: &str) -> Option<String> {
    let site = Url::parse(site_url.trim()).ok()?;
    let link = Url::parse(href).ok()?;
    if link.scheme() != "https"
        || link.host_str()? != site.host_str()?
        || link.port() != site.port()
    {
        return None;
    }
    let mut parts = link.path_segments()?.filter(|part| !part.is_empty());
    match (parts.next(), parts.next(), parts.next()) {
        (Some("browse"), Some(key), None) => Some(key.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;
    use tempfile::TempDir;

    const SITE: &str = "https://example.atlassian.net/";
    const PROJECT: &str =
        "INSERT INTO cache.space (id, key, name, raw) VALUES ('10001', 'NW', 'Northwind', '{}')";
    const ISSUE: &str = "INSERT INTO cache.issue (id, key, project_id, summary, issue_type, status_id, \
        status_category, created_at, updated_at, synced_at) \
        VALUES ('10042', 'NW-123', '10001', 'Mount the column', 'Task', '1', 'new', \
        '2026-01-05T09:00:00Z', '2026-01-05T09:00:00Z', '2026-01-05T09:00:00Z')";

    async fn db_with_issue() -> (TempDir, Db) {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        db.write(|tx, _| {
            tx.execute_batch(PROJECT)?;
            tx.execute_batch(ISSUE)?;
            Ok(())
        })
        .await
        .unwrap();
        (dir, db)
    }

    #[tokio::test]
    async fn a_browse_link_on_the_site_resolves_to_the_cached_issue_id() {
        let (_dir, db) = db_with_issue().await;
        for site in [SITE, "https://example.atlassian.net"] {
            let id = issue_at_link(&db, site, "https://example.atlassian.net/browse/NW-123")
                .await
                .unwrap();
            assert_eq!(id.as_deref(), Some("10042"), "{site}");
        }
    }

    #[tokio::test]
    async fn a_query_or_fragment_after_the_key_still_resolves() {
        let (_dir, db) = db_with_issue().await;
        for href in [
            "https://example.atlassian.net/browse/NW-123?focusedCommentId=5",
            "https://example.atlassian.net/browse/NW-123#comment",
            "https://example.atlassian.net/browse/NW-123/",
        ] {
            let id = issue_at_link(&db, SITE, href).await.unwrap();
            assert_eq!(id.as_deref(), Some("10042"), "{href}");
        }
    }

    #[tokio::test]
    async fn a_key_taskboard_does_not_hold_resolves_to_nothing() {
        let (_dir, db) = db_with_issue().await;
        let id = issue_at_link(&db, SITE, "https://example.atlassian.net/browse/NW-999")
            .await
            .unwrap();
        assert_eq!(id, None);
    }

    #[tokio::test]
    async fn the_key_lookup_is_exact_case() {
        let (_dir, db) = db_with_issue().await;
        let id = issue_at_link(&db, SITE, "https://example.atlassian.net/browse/nw-123")
            .await
            .unwrap();
        assert_eq!(id, None);
    }

    #[tokio::test]
    async fn links_that_are_not_issue_pages_on_the_site_resolve_to_nothing() {
        let (_dir, db) = db_with_issue().await;
        for href in [
            "https://other.example.com/browse/NW-123",
            "http://example.atlassian.net/browse/NW-123",
            "https://example.atlassian.net:8443/browse/NW-123",
            "https://example.atlassian.net/browse/",
            "https://example.atlassian.net/browse",
            "https://example.atlassian.net/browse/NW-123/extra",
            "https://example.atlassian.net/projects/NW",
            "not a url",
            "",
        ] {
            let id = issue_at_link(&db, SITE, href).await.unwrap();
            assert_eq!(id, None, "{href}");
        }
    }

    #[tokio::test]
    async fn an_empty_or_unparsable_site_url_resolves_to_nothing() {
        let (_dir, db) = db_with_issue().await;
        for site in ["", "   ", "example"] {
            let id = issue_at_link(&db, site, "https://example.atlassian.net/browse/NW-123")
                .await
                .unwrap();
            assert_eq!(id, None, "{site:?}");
        }
    }
}
