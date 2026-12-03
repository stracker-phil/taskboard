//! An issue as the peek shows it, on the demo site synced from the in-process fake Jira into a temp database.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, NaiveDate, Utc};
use tempfile::TempDir;

use taskboard_lib::connection::{
    ConnectionInput, JiraAccess, fetch_versions, refresh_projects, save, track_project,
};
use taskboard_lib::db::{Changes, Db};
use taskboard_lib::error::{AppResult, ErrorKind};
use taskboard_lib::field_choice::field_choice_set;
use taskboard_lib::inbox;
use taskboard_lib::issues::{
    ActivityItem, ChangeValue, CustomField, InlineImage, IssueDetail, IssueLink,
    MAX_INLINE_IMAGE_BYTES, RelatedIssue, WebLink, WebLinkKind, attachment_file, attachment_image,
    image_response, issue_activity, issue_forget, issue_get, issue_other_web_links, issue_related,
    issue_sync_comments, issue_sync_history, issue_sync_web_links, issue_web_links, linked_keys,
};
use taskboard_lib::jira::{Limiter, TokenKind};
use taskboard_lib::lists::Viewer;
use taskboard_lib::secrets::MemorySecrets;
use taskboard_lib::space_config::{FieldVisibility, space_set_field};
use taskboard_lib::status_style::{Style, status_style_set, status_style_set_app};
use taskboard_lib::store::settings::SettingsStore;
use taskboard_lib::sync::{Emit, SyncContext, full_sync, source_for};
use taskboard_lib::test_support::demo::{self, DEMO_NOW, ME_EMAIL, REVIEWER};
use taskboard_lib::test_support::fake_jira::{DEMO_TOKEN, FakeJira};
use taskboard_lib::test_support::temp_config_dir;
use taskboard_lib::views::rows::{self, Cell, EpicChip, Person};
use taskboard_lib::views::{view_set_columns, views_of};

const LATER_UTC: &str = "2026-10-28T13:00:00.000Z";
const NW_PROJECT_ID: &str = "10001";
const ME_ACCOUNT_ID: &str = "712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e01";
const MARTA_ACCOUNT_ID: &str = "712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e03";
const PROJECT_IDS: [&str; 5] = ["10001", "10002", "10003", "10004", "10005"];

fn viewer() -> Viewer {
    Viewer {
        me: Some(ME_ACCOUNT_ID.into()),
        time_zone: Some("Europe/Berlin".into()),
        now: DEMO_NOW.parse::<DateTime<Utc>>().unwrap(),
    }
}

struct Site {
    fake: FakeJira,
    _dir: TempDir,
    ctx: SyncContext,
    clock_minutes: AtomicI64,
}

impl Site {
    async fn new() -> Self {
        let dir = temp_config_dir();
        let ctx = SyncContext {
            settings: SettingsStore::open(dir.path()),
            access: JiraAccess::new(
                Arc::new(MemorySecrets::default()),
                Arc::new(Limiter::new(1000, 1000)),
            ),
            db: Db::open(dir.path()).unwrap(),
        };
        let fake = FakeJira::start_demo().await;
        let input = ConnectionInput {
            site_url: fake.url().to_string(),
            email: ME_EMAIL.into(),
            token_kind: TokenKind::Classic,
            token_expires: None,
            cloud_id: None,
        };
        save(
            &ctx.settings,
            &ctx.access,
            input,
            Some(DEMO_TOKEN.into()),
            NaiveDate::from_ymd_opt(2026, 10, 28).unwrap(),
        )
        .await
        .unwrap();
        let client = fake.client(TokenKind::Classic);
        refresh_projects(&ctx.db, &client).await.unwrap();
        for id in PROJECT_IDS {
            fetch_versions(&ctx.db, &client, id.into()).await.unwrap();
            track_project(&ctx.db, id.into(), true).await.unwrap();
        }
        let emit: Emit = Arc::new(|_| {});
        full_sync(&ctx, &*emit).await.unwrap();
        Self {
            fake,
            _dir: dir,
            ctx,
            clock_minutes: AtomicI64::new(0),
        }
    }

    fn db(&self) -> &Db {
        &self.ctx.db
    }

    async fn id_of(&self, key: &str) -> String {
        let key = key.to_string();
        self.db()
            .read(move |conn| {
                Ok(
                    conn.query_row("SELECT id FROM cache.issue WHERE key = ?1", [&key], |r| {
                        r.get::<_, String>(0)
                    })?,
                )
            })
            .await
            .unwrap()
    }

    async fn status_of(&self, key: &str) -> String {
        let key = key.to_string();
        self.db()
            .read(move |conn| {
                Ok(conn.query_row(
                    "SELECT status_id FROM cache.issue WHERE key = ?1",
                    [&key],
                    |r| r.get::<_, String>(0),
                )?)
            })
            .await
            .unwrap()
    }

    async fn detail(&self, key: &str) -> IssueDetail {
        let id = self.id_of(key).await;
        issue_get(self.db(), viewer(), id).await.unwrap()
    }

    async fn activity(&self, key: &str) -> Vec<ActivityItem> {
        let id = self.id_of(key).await;
        issue_activity(self.db(), viewer(), id).await.unwrap()
    }

    async fn related(&self, key: &str) -> taskboard_lib::issues::Related {
        let id = self.id_of(key).await;
        issue_related(self.db(), viewer(), id).await.unwrap()
    }

    async fn sync_comments(&self, key: &str) -> bool {
        let id = self.id_of(key).await;
        let connection = self.ctx.settings.get().connection;
        let source = source_for(&self.ctx.access, &connection).unwrap();
        issue_sync_comments(self.db(), source.as_ref(), id)
            .await
            .unwrap()
    }

    /// Syncs at `minutes` after the demo's now.
    async fn try_sync_web_links_at(&self, key: &str, minutes: i64) -> AppResult<bool> {
        let id = self.id_of(key).await;
        let connection = self.ctx.settings.get().connection;
        let source = source_for(&self.ctx.access, &connection).unwrap();
        let now = viewer().now + chrono::Duration::minutes(minutes);
        issue_sync_web_links(self.db(), source.as_ref(), id, now).await
    }

    /// Each call happens 6 minutes after the previous one, so none is answered from the freshness window.
    async fn try_sync_web_links(&self, key: &str) -> AppResult<bool> {
        let minutes = self.clock_minutes.fetch_add(6, Ordering::SeqCst);
        self.try_sync_web_links_at(key, minutes).await
    }

    async fn web_link_fetches(&self, key: &str) -> usize {
        let path = format!("/rest/api/3/issue/{}/remotelink", self.id_of(key).await);
        self.fake.paths().iter().filter(|p| **p == path).count()
    }

    async fn sync_web_links(&self, key: &str) -> bool {
        self.try_sync_web_links(key).await.unwrap()
    }

    async fn web_links(&self, key: &str) -> Vec<WebLink> {
        let id = self.id_of(key).await;
        issue_web_links(self.db(), id).await.unwrap()
    }

    async fn other_web_links(&self, key: &str) -> Vec<WebLink> {
        let id = self.id_of(key).await;
        issue_other_web_links(self.db(), id).await.unwrap()
    }

    /// Syncs the history at `minutes` after the demo's now.
    async fn try_sync_history_at(&self, key: &str, minutes: i64) -> AppResult<bool> {
        let id = self.id_of(key).await;
        let connection = self.ctx.settings.get().connection;
        let source = source_for(&self.ctx.access, &connection).unwrap();
        let now = viewer().now + chrono::Duration::minutes(minutes);
        issue_sync_history(self.db(), source.as_ref(), id, now).await
    }

    /// Each call happens 6 minutes after the previous one, so none is answered from the freshness window.
    async fn try_sync_history(&self, key: &str) -> AppResult<bool> {
        let minutes = self.clock_minutes.fetch_add(6, Ordering::SeqCst);
        self.try_sync_history_at(key, minutes).await
    }

    async fn sync_history(&self, key: &str) -> bool {
        self.try_sync_history(key).await.unwrap()
    }

    async fn attachment_id(&self, key: &str, filename: &str) -> String {
        self.detail(key)
            .await
            .attachments
            .into_iter()
            .find(|a| a.filename == filename)
            .unwrap_or_else(|| panic!("{filename} on {key}"))
            .id
    }

    async fn open_attachment(
        &self,
        root: &Path,
        issue_id: &str,
        attachment_id: &str,
    ) -> AppResult<PathBuf> {
        let connection = self.ctx.settings.get().connection;
        let source = source_for(&self.ctx.access, &connection).unwrap();
        attachment_file(
            self.db(),
            source.as_ref(),
            root,
            issue_id.into(),
            attachment_id.into(),
        )
        .await
    }

    async fn inline_image(
        &self,
        root: &Path,
        issue_id: &str,
        attachment_id: &str,
    ) -> AppResult<Option<InlineImage>> {
        let connection = self.ctx.settings.get().connection;
        let source = source_for(&self.ctx.access, &connection).unwrap();
        attachment_image(
            self.db(),
            source.as_ref(),
            root,
            issue_id.into(),
            attachment_id.into(),
        )
        .await
    }

    /// Makes the tracker list `attachment_id` of `key` with `size` bytes.
    async fn list_attachment_size(&self, key: &str, attachment_id: &str, size: u64) {
        let mut raw = self.raw_of(key).await;
        let list = raw["fields"]["attachment"].as_array_mut().unwrap();
        let item = list.iter_mut().find(|a| a["id"] == attachment_id).unwrap();
        item["size"] = serde_json::json!(size);
        let (raw, key) = (raw.to_string(), key.to_string());
        self.db()
            .write(move |tx, _| {
                tx.execute(
                    "UPDATE cache.issue_body SET raw = ?1
                     WHERE issue_id = (SELECT id FROM cache.issue WHERE key = ?2)",
                    [&raw, &key],
                )?;
                Ok(())
            })
            .await
            .unwrap();
    }

    fn attachment_downloads(&self) -> usize {
        self.fake
            .paths()
            .iter()
            .filter(|p| p.contains("attachment/content"))
            .count()
    }

    async fn history_fetches(&self, key: &str) -> usize {
        let path = format!("/rest/api/3/issue/{}/changelog", self.id_of(key).await);
        self.fake.paths().iter().filter(|p| **p == path).count()
    }

    async fn changes(&self, key: &str) -> Vec<ActivityItem> {
        self.activity(key)
            .await
            .into_iter()
            .filter(|item| matches!(item, ActivityItem::Change { .. }))
            .collect()
    }

    async fn resync(&self) {
        let emit: Emit = Arc::new(|_| {});
        full_sync(&self.ctx, &*emit).await.unwrap();
    }

    async fn execute(&self, sql: &'static str) {
        self.db()
            .write(move |tx, _| {
                tx.execute(sql, [])?;
                Ok(())
            })
            .await
            .unwrap();
    }

    fn comment_fetches(&self, key: &str) -> usize {
        let path = format!("/rest/api/3/issue/{key}/comment");
        self.fake.paths().iter().filter(|p| **p == path).count()
    }

    async fn comment_count_in_cache(&self, key: &str) -> i64 {
        let key = key.to_string();
        self.db()
            .read(move |conn| {
                Ok(conn.query_row(
                    "SELECT COUNT(*) FROM cache.comment c JOIN cache.issue i ON i.id = c.issue_id
                     WHERE i.key = ?1",
                    [&key],
                    |r| r.get::<_, i64>(0),
                )?)
            })
            .await
            .unwrap()
    }

    /// The stored ADF of each of the issue's comments, as JSON.
    async fn comment_adfs(&self, key: &str) -> Vec<Option<serde_json::Value>> {
        let key = key.to_string();
        self.db()
            .read(move |conn| {
                let mut query = conn.prepare(
                    "SELECT c.body_adf FROM cache.comment c JOIN cache.issue i ON i.id = c.issue_id
                     WHERE i.key = ?1 ORDER BY c.created_at",
                )?;
                let rows = query.query_map([&key], |r| r.get::<_, Option<String>>(0))?;
                let adfs: Vec<Option<String>> = rows.collect::<Result<_, _>>()?;
                Ok(adfs
                    .into_iter()
                    .map(|adf| adf.map(|json| serde_json::from_str(&json).unwrap()))
                    .collect())
            })
            .await
            .unwrap()
    }

    async fn raw_of(&self, key: &str) -> serde_json::Value {
        let key = key.to_string();
        let raw = self
            .db()
            .read(move |conn| {
                Ok(conn.query_row(
                    "SELECT b.raw FROM cache.issue_body b JOIN cache.issue i ON i.id = b.issue_id
                     WHERE i.key = ?1",
                    [&key],
                    |r| r.get::<_, String>(0),
                )?)
            })
            .await
            .unwrap();
        serde_json::from_str(&raw).unwrap()
    }

    async fn count_rows(&self, sql: String) -> i64 {
        self.db()
            .read(move |conn| Ok(conn.query_row(&sql, [], |r| r.get::<_, i64>(0))?))
            .await
            .unwrap()
    }

    /// Rows of the issue in the tables `issue_forget` clears, as
    /// `(issue, comments, changes, seen, search)`.
    async fn rows_of(&self, id: &str) -> (i64, i64, i64, i64, i64) {
        (
            self.count_rows(format!(
                "SELECT COUNT(*) FROM cache.issue WHERE id = '{id}'"
            ))
            .await,
            self.count_rows(format!(
                "SELECT COUNT(*) FROM cache.comment WHERE issue_id = '{id}'"
            ))
            .await,
            self.count_rows(format!(
                "SELECT COUNT(*) FROM cache.issue_change WHERE issue_id = '{id}'"
            ))
            .await,
            self.count_rows(format!(
                "SELECT COUNT(*) FROM issue_seen WHERE issue_id = '{id}'"
            ))
            .await,
            self.count_rows(format!(
                "SELECT COUNT(*) FROM cache.issue_fts WHERE rowid = {id}"
            ))
            .await,
        )
    }

    /// Opts the fields in for both places and syncs again: values are downloaded only for chosen fields.
    async fn opt_in(&self, fields: &[&str]) {
        for id in fields {
            field_choice_set(self.db(), id.to_string(), true, true)
                .await
                .unwrap();
        }
        self.resync().await;
    }

    async fn show_reviewer_column(&self) {
        self.opt_in(&[REVIEWER]).await;
        let space = self
            .db()
            .read(|conn| {
                Ok(conn.query_row(
                    "SELECT id FROM filter_list WHERE kind = 'space' AND project_id = ?1",
                    [NW_PROJECT_ID],
                    |r| r.get::<_, i64>(0),
                )?)
            })
            .await
            .unwrap();
        let view = views_of(self.db(), space).await.unwrap()[0].id;
        view_set_columns(self.db(), view, vec!["assignee".into(), REVIEWER.into()])
            .await
            .unwrap();
        self.resync().await;
    }
}

fn alex() -> Person {
    rows::person(ME_ACCOUNT_ID, "Alex Morgan", Some(ME_ACCOUNT_ID))
}

fn marta() -> Person {
    rows::person(MARTA_ACCOUNT_ID, "Marta Klein", Some(ME_ACCOUNT_ID))
}

fn keys(issues: &[RelatedIssue]) -> Vec<&str> {
    issues.iter().map(|i| i.key.as_str()).collect()
}

fn comment_times(items: &[ActivityItem]) -> Vec<&str> {
    items
        .iter()
        .filter_map(|item| match item {
            ActivityItem::Comment { at, .. } => Some(at.as_str()),
            ActivityItem::Change { .. } => None,
        })
        .collect()
}

fn comment_htmls(items: &[ActivityItem]) -> Vec<Option<&str>> {
    items
        .iter()
        .filter_map(|item| match item {
            ActivityItem::Comment { body_html, .. } => Some(body_html.as_deref()),
            ActivityItem::Change { .. } => None,
        })
        .collect()
}

fn done_status() -> serde_json::Value {
    serde_json::json!({
        "id": "10001",
        "name": "Done",
        "statusCategory": { "id": 3, "key": "done", "name": "Done" },
    })
}

fn later() -> DateTime<Utc> {
    DEMO_NOW.parse::<DateTime<Utc>>().unwrap() + chrono::Duration::hours(2)
}

const MENTION_ME: &str = "<span class=\"adf-mention adf-mention--me\">@Alex Morgan</span>";
const MENTION_MARTA: &str = "<span class=\"adf-mention\">@Marta Klein</span>";

fn demo_user(account_id: &str) -> serde_json::Value {
    demo::demo()
        .users
        .into_iter()
        .find(|user| user["accountId"] == account_id)
        .unwrap()
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_comment_marks_the_viewers_own_mention_and_leaves_others_plain() {
    let site = Site::new().await;
    site.fake.set_now(later());
    let me = demo_user(ME_ACCOUNT_ID);
    let marta = demo_user(MARTA_ACCOUNT_ID);
    site.fake
        .add_mention("NW-1042", marta.clone(), "Please check the Alpine", &me);
    site.fake
        .add_mention("NW-1042", me.clone(), "Marta knows the Danube", &marta);
    let emit: Emit = Arc::new(|_| {});
    full_sync(&site.ctx, &*emit).await.unwrap();

    let bodies: Vec<String> = site
        .activity("NW-1042")
        .await
        .into_iter()
        .filter_map(|item| match item {
            ActivityItem::Comment { body_html, .. } => body_html,
            ActivityItem::Change { .. } => None,
        })
        .collect();

    let body_with = |text: &str| bodies.iter().find(|b| b.contains(text)).expect(text);
    let mine = body_with("Alpine");
    assert!(mine.contains(MENTION_ME), "{mine}");
    let hers = body_with("Danube");
    assert!(hers.contains(MENTION_MARTA), "{hers}");
    assert!(!hers.contains("adf-mention--me"), "{hers}");
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_activity_lists_no_change_for_a_mention() {
    let site = Site::new().await;
    site.fake.set_now(later());
    site.fake.add_mention(
        "NW-1042",
        demo_user(MARTA_ACCOUNT_ID),
        "Please check the Alpine",
        &demo_user(ME_ACCOUNT_ID),
    );
    let emit: Emit = Arc::new(|_| {});
    full_sync(&site.ctx, &*emit).await.unwrap();

    let fields: Vec<String> = site
        .activity("NW-1042")
        .await
        .into_iter()
        .filter_map(|item| match item {
            ActivityItem::Change { field, .. } => Some(field),
            ActivityItem::Comment { .. } => None,
        })
        .collect();

    assert!(!fields.contains(&"mention".to_string()), "{fields:?}");
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_description_marks_the_viewers_own_mention_and_leaves_others_plain() {
    let site = Site::new().await;
    site.execute(
        r#"UPDATE cache.issue_body SET
             description_adf = '{"type":"doc","version":1,"content":[{"type":"paragraph","content":[
               {"type":"mention","attrs":{"id":"712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e01","text":"@Alex Morgan"}},
               {"type":"text","text":" and "},
               {"type":"mention","attrs":{"id":"712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e03","text":"@Marta Klein"}}]}]}'
           WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')"#,
    )
    .await;

    let html = site.detail("NW-1042").await.description_html;

    assert_eq!(
        html,
        Some(format!("<p>{MENTION_ME} and {MENTION_MARTA}</p>"))
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_shows_its_key_type_summary_and_status() {
    let site = Site::new().await;

    let detail = site.detail("NW-1042").await;

    assert_eq!(detail.id, site.id_of("NW-1042").await);
    assert_eq!(detail.key, "NW-1042");
    assert_eq!(detail.issue_type, "Story");
    assert_eq!(
        detail.summary,
        "Checkout: address validation for DACH postcodes"
    );
    assert_eq!(detail.status_name, "In Progress");
    assert_eq!(detail.style, Style::Progress);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn statuses_in_review_and_done_get_their_styles() {
    let site = Site::new().await;

    for (key, status_name, style) in [
        ("NW-1038", "In Review", Style::Review),
        ("NW-1021", "Done", Style::Done),
    ] {
        let detail = site.detail(key).await;

        assert_eq!(detail.status_name, status_name, "{key}");
        assert_eq!(detail.style, style, "{key}");
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_chosen_status_style_wins_over_the_detected_one() {
    let site = Site::new().await;
    let status = site.status_of("NW-1038").await;
    status_style_set(
        site.db(),
        NW_PROJECT_ID.into(),
        status.clone(),
        Some(Style::Blocked),
    )
    .await
    .unwrap();

    assert_eq!(site.detail("NW-1038").await.style, Style::Blocked);

    status_style_set(site.db(), NW_PROJECT_ID.into(), status, None)
        .await
        .unwrap();

    assert_eq!(site.detail("NW-1038").await.style, Style::Review);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_child_of_an_epic_shows_the_epic_chip() {
    let site = Site::new().await;

    let detail = site.detail("NW-1042").await;

    assert_eq!(
        detail.epic,
        Some(EpicChip {
            id: site.id_of("NW-1020").await,
            name: "Checkout".into(),
            color: 1,
        })
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_epic_has_no_epic_chip_and_is_marked_as_epic() {
    let site = Site::new().await;

    let epic = site.detail("NW-1020").await;
    let story = site.detail("NW-1042").await;

    assert!(epic.is_epic);
    assert_eq!(epic.issue_type, "Epic");
    assert_eq!(epic.epic, None);
    assert!(!story.is_epic);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn releases_are_listed_by_version_name() {
    let site = Site::new().await;

    assert_eq!(site.detail("NW-1042").await.releases, ["2.4.0"]);
    assert_eq!(site.detail("NW-1049").await.releases, ["2.5.0"]);
    assert!(site.detail("NW-1055").await.releases.is_empty());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_demo_account_is_the_assignee_with_color_one() {
    let site = Site::new().await;

    let detail = site.detail("NW-1042").await;

    assert_eq!(detail.assignees.len(), 1);
    let assignee = &detail.assignees[0];
    assert_eq!(assignee.account_id, ME_ACCOUNT_ID);
    assert_eq!(assignee.name, "Alex Morgan");
    assert_eq!(assignee.initials, "AM");
    assert_eq!(assignee.color, 1);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_is_assigned_to_me_only_when_the_assignee_is_the_viewers_account() {
    let site = Site::new().await;
    let unassigned = site.id_of("NW-1055").await;
    site.db()
        .write(move |tx, _| {
            tx.execute(
                "UPDATE cache.issue SET assignee_id = NULL WHERE id = ?1",
                [unassigned],
            )?;
            Ok(())
        })
        .await
        .unwrap();

    for (key, expected) in [("NW-1042", true), ("NW-1044", false), ("NW-1055", false)] {
        assert_eq!(site.detail(key).await.assigned_to_me, expected, "{key}");
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn no_issue_is_assigned_to_me_when_the_viewer_has_no_account() {
    let site = Site::new().await;
    let id = site.id_of("NW-1042").await;
    let viewer = Viewer {
        me: None,
        ..viewer()
    };

    let detail = issue_get(site.db(), viewer, id).await.unwrap();

    assert!(!detail.assigned_to_me);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_reporter_is_a_person_other_than_me() {
    let site = Site::new().await;

    let reporter = site.detail("NW-1038").await.reporter.expect("a reporter");

    assert_eq!(
        reporter,
        rows::person(MARTA_ACCOUNT_ID, "Marta Klein", Some(ME_ACCOUNT_ID))
    );
    assert_eq!(reporter.initials, "MK");
    assert_ne!(reporter.color, 1);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn labels_come_with_their_tint() {
    let site = Site::new().await;

    let detail = site.detail("NW-1042").await;

    assert_eq!(detail.labels, [rows::label("frontend")]);
    assert!(site.detail("NW-1059").await.labels.is_empty());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_due_date_is_formatted_like_the_list() {
    let site = Site::new().await;

    assert_eq!(site.detail("NW-1042").await.due.as_deref(), Some("Oct 30"));
    assert_eq!(site.detail("NW-1049").await.due, None);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_description_arrives_as_rendered_html() {
    let site = Site::new().await;

    let html = site
        .detail("NW-1042")
        .await
        .description_html
        .expect("a description");

    assert!(html.contains('<'), "{html}");
    assert!(
        html.contains("Validate the postcode against the selected country"),
        "{html}"
    );
    assert_eq!(site.detail("NW-1049").await.description_html, None);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_description_is_rendered_from_its_adf_over_jiras_lossy_html() {
    let site = Site::new().await;
    site.execute(
        r#"UPDATE cache.issue_body SET
             description_html = '<p>Stored <tt>a</tt><del>b</del>c</p>',
             description_adf = '{"type":"doc","version":1,"content":[{"type":"paragraph","content":[{"type":"text","text":"a->b->c","marks":[{"type":"code"}]}]}]}'
           WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')"#,
    )
    .await;

    let html = site.detail("NW-1042").await.description_html;

    assert_eq!(html.as_deref(), Some("<p><code>a-&gt;b-&gt;c</code></p>"));
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_description_without_usable_adf_shows_the_stored_html() {
    let site = Site::new().await;

    for (sql, label) in [
        (
            "UPDATE cache.issue_body SET description_adf = NULL,
               description_html = '<p>Stored <tt>a</tt><del>b</del>c</p>'
             WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')",
            "no ADF",
        ),
        (
            "UPDATE cache.issue_body SET description_adf = '{not json',
               description_html = '<p>Stored <tt>a</tt><del>b</del>c</p>'
             WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')",
            "malformed JSON",
        ),
        (
            "UPDATE cache.issue_body SET description_adf = '[1, 2]',
               description_html = '<p>Stored <tt>a</tt><del>b</del>c</p>'
             WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')",
            "not a document",
        ),
    ] {
        site.execute(sql).await;

        let html = site.detail("NW-1042").await.description_html;

        assert_eq!(
            html.as_deref(),
            Some("<p>Stored <tt>a</tt><del>b</del>c</p>"),
            "{label}"
        );
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_synced_description_with_inline_markup_keeps_code_and_strike_apart() {
    let site = Site::new().await;

    let html = site
        .detail("NW-1047")
        .await
        .description_html
        .expect("a description");

    assert!(
        html.contains("<code>Shop()-&gt;cart-&gt;get_totals()</code>"),
        "{html}"
    );
    assert!(
        html.contains("<code>--no-cache --currency=EUR</code>"),
        "{html}"
    );
    assert!(html.contains("cart -&gt;totals-&gt; invoice"), "{html}");
    assert!(!html.contains("<del>"), "{html}");
    assert!(!html.contains("<tt>"), "{html}");
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_comment_is_rendered_from_its_adf_over_jiras_lossy_html() {
    let site = Site::new().await;
    site.execute(
        r#"UPDATE cache.comment SET
             body_html = '<p>Stored <tt>a</tt><del>b</del>c</p>',
             body_adf = '{"type":"doc","version":1,"content":[{"type":"paragraph","content":[{"type":"text","text":"a->b->c","marks":[{"type":"code"}]}]}]}'
           WHERE issue_id = '101042'"#,
    )
    .await;

    let items = site.activity("NW-1042").await;

    assert_eq!(
        comment_htmls(&items),
        vec![Some("<p><code>a-&gt;b-&gt;c</code></p>"); 4]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_comment_stored_before_the_adf_column_shows_its_stored_html() {
    let site = Site::new().await;
    site.execute(
        "UPDATE cache.comment SET body_adf = NULL, body_html = '<p>Stored <tt>a</tt></p>'
         WHERE issue_id = '101042'",
    )
    .await;

    let items = site.activity("NW-1042").await;

    assert_eq!(
        comment_htmls(&items),
        vec![Some("<p>Stored <tt>a</tt></p>"); 4]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_synced_comment_with_inline_markup_shows_code_mention_and_status_not_jiras_lossy_tags() {
    let site = Site::new().await;

    let items = site.activity("NW-1047").await;

    let htmls = comment_htmls(&items);
    assert_eq!(htmls.len(), 1);
    let html = htmls[0].expect("a comment body");
    assert!(html.contains("<code>round_half_up()</code>"), "{html}");
    assert!(html.contains("<code>--strict</code>"), "{html}");
    assert!(
        html.contains("<span class=\"adf-mention\">@Alex Morgan</span>"),
        "{html}"
    );
    assert!(html.contains("adf-status"), "{html}");
    assert!(html.contains("Decided"), "{html}");
    assert!(!html.contains("<tt>"), "{html}");
    assert!(!html.contains("<del>"), "{html}");
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_sync_stores_each_comments_body_adf() {
    let site = Site::new().await;

    let stored = site.comment_adfs("NW-1042").await;

    assert_eq!(stored.len(), 4);
    let issue = demo::demo()
        .issues
        .into_iter()
        .find(|issue| issue["key"] == "NW-1042")
        .unwrap();
    let mut comments: Vec<&serde_json::Value> = issue["fields"]["comment"]["comments"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    comments.sort_by_key(|c| c["created"].as_str().unwrap().to_string());
    let from_jira: Vec<Option<serde_json::Value>> =
        comments.iter().map(|c| Some(c["body"].clone())).collect();
    assert_eq!(stored, from_jira);
    assert!(
        stored
            .iter()
            .all(|adf| adf.as_ref().unwrap()["type"] == "doc")
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn fetching_comments_stores_their_body_adf() {
    let site = Site::new().await;
    let expected = site.comment_adfs("NW-1047").await;
    site.execute("UPDATE cache.comment SET body_adf = NULL WHERE issue_id = '101047'")
        .await;
    site.execute("UPDATE cache.issue SET comments_synced_at = NULL WHERE key = 'NW-1047'")
        .await;
    assert_eq!(site.comment_adfs("NW-1047").await, vec![None]);

    assert!(site.sync_comments("NW-1047").await);

    let stored = site.comment_adfs("NW-1047").await;
    assert_eq!(stored, expected);
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].as_ref().unwrap()["type"], "doc");
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_comment_count_matches_the_comments_of_the_issue() {
    let site = Site::new().await;

    assert_eq!(site.detail("NW-1042").await.comment_count, 4);
    assert_eq!(site.detail("NW-1049").await.comment_count, 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_detail_lists_the_attachments_the_sync_stored_with_the_issue() {
    let site = Site::new().await;

    let epic = site.detail("NW-1020").await;

    let found: Vec<(&str, &str)> = epic
        .attachments
        .iter()
        .map(|a| (a.filename.as_str(), a.badge.as_str()))
        .collect();
    assert_eq!(
        found,
        [("release-notes.pdf", "PDF"), ("checkout-flow.png", "PNG")]
    );
    assert_eq!(epic.attachments[0].size.as_deref(), Some("1.2 MB"));
    assert_eq!(
        epic.attachments[0].author_name.as_deref(),
        Some("Marta Klein")
    );
    assert!(site.detail("NW-1049").await.attachments.is_empty());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_marked_gone_says_so() {
    let site = Site::new().await;
    assert!(!site.detail("NW-1042").await.gone);
    site.db()
        .write(|tx, _| {
            tx.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1042'", [])?;
            Ok(())
        })
        .await
        .unwrap();

    assert!(site.detail("NW-1042").await.gone);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_detail_serializes_with_camel_case_keys() {
    let site = Site::new().await;

    let value = serde_json::to_value(site.detail("NW-1042").await).unwrap();

    for key in [
        "issueType",
        "statusName",
        "descriptionHtml",
        "commentCount",
        "isEpic",
        "createdAt",
        "updatedAt",
        "syncedAt",
    ] {
        assert!(value.get(key).is_some(), "{key}");
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_detail_carries_the_time_the_sync_stored_the_issue() {
    let site = Site::new().await;
    site.execute(
        "UPDATE cache.issue SET synced_at = '2026-10-20T08:15:00.000Z' WHERE key = 'NW-1042'",
    )
    .await;

    let detail = site.detail("NW-1042").await;

    assert_eq!(detail.synced_at, "2026-10-20T08:15:00.000Z");
    assert_eq!(
        serde_json::to_value(&detail).unwrap()["syncedAt"],
        serde_json::json!("2026-10-20T08:15:00.000Z")
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn forgetting_a_gone_issue_removes_it_with_its_comments_changes_seen_row_and_search_row() {
    let site = Site::new().await;
    let id = site.id_of("NW-1042").await;
    site.execute(
        "INSERT INTO cache.issue_change (issue_id, field, old_value, new_value, changed_at)
         VALUES ((SELECT id FROM cache.issue WHERE key = 'NW-1042'), 'summary', 'a', 'b',
                 '2026-10-28T09:00:00.000Z')",
    )
    .await;
    site.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1042'")
        .await;
    let before = site.rows_of(&id).await;
    assert!(
        before.0 == 1 && before.1 > 0 && before.2 > 0 && before.3 == 1 && before.4 == 1,
        "{before:?}"
    );

    issue_forget(site.db(), id.clone()).await.unwrap();

    assert_eq!(site.rows_of(&id).await, (0, 0, 0, 0, 0));
    let err = issue_get(site.db(), viewer(), id).await.unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn forgetting_a_gone_issue_keeps_the_other_issues() {
    let site = Site::new().await;
    let total = site
        .count_rows("SELECT COUNT(*) FROM cache.issue".into())
        .await;
    site.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1042'")
        .await;

    issue_forget(site.db(), site.id_of("NW-1042").await)
        .await
        .unwrap();

    assert_eq!(
        site.count_rows("SELECT COUNT(*) FROM cache.issue".into())
            .await,
        total - 1
    );
    assert!(!site.detail("NW-1049").await.gone);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_live_issue_cannot_be_forgotten_and_stays() {
    let site = Site::new().await;
    let id = site.id_of("NW-1042").await;
    let before = site.rows_of(&id).await;

    let err = issue_forget(site.db(), id.clone()).await.unwrap_err();

    assert_eq!(err.kind(), ErrorKind::InvalidInput);
    assert_eq!(site.rows_of(&id).await, before);
    assert_eq!(before.0, 1);
    assert_eq!(before.4, 1);
    assert!(!site.detail("NW-1042").await.gone);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn forgetting_an_unknown_issue_is_not_found() {
    let site = Site::new().await;

    let err = issue_forget(site.db(), "99999999".into())
        .await
        .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_unknown_id_is_not_found() {
    let site = Site::new().await;

    let err = issue_get(site.db(), viewer(), "99999999".into())
        .await
        .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_activity_lists_the_comments_newest_first_with_their_authors() {
    let site = Site::new().await;

    let items = site.activity("NW-1042").await;

    let comments: Vec<(Option<Person>, bool)> = items
        .iter()
        .filter_map(|item| match item {
            ActivityItem::Comment { author, edited, .. } => Some((author.clone(), *edited)),
            ActivityItem::Change { .. } => None,
        })
        .collect();
    assert_eq!(
        comments,
        [
            (Some(marta()), false),
            (Some(marta()), false),
            (Some(alex()), false),
            (Some(marta()), false),
        ]
    );
    let times = comment_times(&items);
    assert_eq!(times.len(), 4);
    assert!(times.is_sorted_by(|a, b| a >= b), "{times:?}");
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_change_newer_than_the_comments_comes_before_them_in_the_activity() {
    let site = Site::new().await;
    site.fake.set_now(later());
    site.fake
        .edit_issue("NW-1042", |fields| fields["status"] = done_status());

    site.resync().await;

    let items = site.activity("NW-1042").await;
    let times: Vec<&str> = items
        .iter()
        .map(|item| match item {
            ActivityItem::Comment { at, .. } | ActivityItem::Change { at, .. } => at.as_str(),
        })
        .collect();
    assert_eq!(comment_times(&items).len(), 4);
    assert!(
        matches!(&items[0], ActivityItem::Change { at, .. } if at == LATER_UTC),
        "{items:?}"
    );
    assert!(times.is_sorted_by(|a, b| a >= b), "{times:?}");
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_first_sync_records_no_changes_so_only_comments_show() {
    let site = Site::new().await;

    let items = site.activity("NW-1042").await;

    assert_eq!(comment_times(&items).len(), items.len());
    assert!(site.activity("NW-1049").await.is_empty());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_created_after_the_first_sync_shows_a_created_change() {
    let site = Site::new().await;
    site.fake.set_now(later());
    let key = site
        .fake
        .add_issue("NW-1055", "NW", "Order confirmation email: shipping notice");

    site.resync().await;

    assert_eq!(
        site.activity(&key).await,
        [ActivityItem::Change {
            field: "created".into(),
            from: None,
            to: Some(ChangeValue::Text(key.clone())),
            author: None,
            at: LATER_UTC.into(),
            fresh: true,
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_status_edited_on_the_site_shows_as_a_change_with_names_and_styles() {
    let site = Site::new().await;
    site.execute("UPDATE issue_seen SET seen_at = '2026-10-28T10:00:00.000Z'")
        .await;
    site.fake.set_now(later());
    site.fake
        .edit_issue("NW-1044", |fields| fields["status"] = done_status());

    site.resync().await;

    assert_eq!(
        site.activity("NW-1044").await,
        [ActivityItem::Change {
            field: "status".into(),
            from: Some(ChangeValue::Status {
                name: "In Review".into(),
                style: Style::Review,
            }),
            to: Some(ChangeValue::Status {
                name: "Done".into(),
                style: Style::Done,
            }),
            author: None,
            at: LATER_UTC.into(),
            fresh: true,
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_chosen_status_style_colors_the_status_change() {
    let site = Site::new().await;
    let status = site.status_of("NW-1044").await;
    status_style_set(
        site.db(),
        NW_PROJECT_ID.into(),
        status,
        Some(Style::Blocked),
    )
    .await
    .unwrap();
    site.fake.set_now(later());
    site.fake
        .edit_issue("NW-1044", |fields| fields["status"] = done_status());

    site.resync().await;

    let items = site.activity("NW-1044").await;
    let [ActivityItem::Change { from, .. }] = items.as_slice() else {
        panic!("expected one change, got {items:?}");
    };
    assert_eq!(
        *from,
        Some(ChangeValue::Status {
            name: "In Review".into(),
            style: Style::Blocked,
        })
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_assignee_edited_on_the_site_shows_as_a_change_between_people() {
    let site = Site::new().await;
    site.execute("UPDATE issue_seen SET seen_at = '2026-10-28T10:00:00.000Z'")
        .await;
    site.fake.set_now(later());
    let marta_user = demo::demo()
        .users
        .iter()
        .find(|u| u["accountId"] == MARTA_ACCOUNT_ID)
        .cloned()
        .expect("Marta is a demo user");
    site.fake
        .edit_issue("NW-1049", |fields| fields["assignee"] = marta_user);

    site.resync().await;

    assert_eq!(
        site.activity("NW-1049").await,
        [ActivityItem::Change {
            field: "assignee".into(),
            from: Some(ChangeValue::Person(alex())),
            to: Some(ChangeValue::Person(marta())),
            author: None,
            at: LATER_UTC.into(),
            fresh: true,
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_epic_lists_its_issues_open_ones_by_status_then_key_and_done_ones_by_key() {
    let site = Site::new().await;

    let children = site.related("NW-1020").await.children;

    assert_eq!(
        keys(&children.open),
        ["NW-1042", "NW-1047", "NW-1038", "NW-1035", "NW-1051"]
    );
    assert_eq!(
        keys(&children.done),
        ["NW-1021", "NW-1024", "NW-1026", "NW-1031"]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_task_lists_its_subtasks_open_and_done() {
    let site = Site::new().await;

    let children = site.related("NW-1042").await.children;

    assert_eq!(keys(&children.open), ["NW-1060", "NW-1059"]);
    assert_eq!(keys(&children.done), ["NW-1043", "NW-1045"]);
    assert_eq!(children.open[1].issue_type, "Subtask");
    assert_eq!(children.open[1].style, Style::Todo);
    assert_eq!(children.open[1].assignee, Some(alex()));
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_without_children_or_links_has_nothing_related() {
    let site = Site::new().await;

    let related = site.related("NW-1046").await;

    assert!(related.children.open.is_empty());
    assert!(related.children.done.is_empty());
    assert!(related.links.is_empty());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_blocking_issue_links_to_the_blocked_one_with_its_cached_status() {
    let site = Site::new().await;

    let links = site.related("NW-1042").await.links;

    assert_eq!(
        links,
        [IssueLink {
            relation: "blocks".into(),
            issue: RelatedIssue {
                id: Some(site.id_of("NW-1051").await),
                key: "NW-1051".into(),
                summary: "Guest checkout: remember shipping country".into(),
                style: Style::Todo,
                issue_type: "Story".into(),
                assignee: Some(alex()),
                changed: false,
            },
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_blocked_issue_links_back_with_the_inward_words() {
    let site = Site::new().await;

    let links = site.related("NW-1051").await.links;

    assert_eq!(
        links,
        [IssueLink {
            relation: "is blocked by".into(),
            issue: RelatedIssue {
                id: Some(site.id_of("NW-1042").await),
                key: "NW-1042".into(),
                summary: "Checkout: address validation for DACH postcodes".into(),
                style: Style::Progress,
                issue_type: "Story".into(),
                assignee: Some(alex()),
                changed: false,
            },
        }]
    );
}

impl Site {
    async fn linked_keys(&self, key: &str) -> Vec<String> {
        let id = self.id_of(key).await;
        self.db()
            .read(move |conn| linked_keys(conn, &id))
            .await
            .unwrap()
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_linked_keys_name_the_other_issue_on_either_side_of_a_link() {
    let site = Site::new().await;

    assert_eq!(site.linked_keys("NW-1042").await, ["NW-1051"]);
    assert_eq!(site.linked_keys("NW-1051").await, ["NW-1042"]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_linked_keys_are_upper_cased() {
    let site = Site::new().await;
    let mut raw = site.raw_of("NW-1042").await;
    raw["fields"]["issuelinks"][0]["outwardIssue"]["key"] = serde_json::json!("nw-1051");
    let raw = raw.to_string();
    site.db()
        .write(move |tx, _| {
            tx.execute(
                "UPDATE cache.issue_body SET raw = ?1
                 WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')",
                [&raw],
            )?;
            Ok(())
        })
        .await
        .unwrap();

    assert_eq!(site.linked_keys("NW-1042").await, ["NW-1051"]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_without_links_has_no_linked_keys() {
    let site = Site::new().await;

    assert_eq!(site.linked_keys("NW-1046").await, Vec::<String>::new());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_linked_issue_the_cache_does_not_hold_shows_the_links_own_fields() {
    let site = Site::new().await;
    site.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1051'")
        .await;

    let links = site.related("NW-1042").await.links;

    assert_eq!(
        links,
        [IssueLink {
            relation: "blocks".into(),
            issue: RelatedIssue {
                id: None,
                key: "NW-1051".into(),
                summary: "Guest checkout: remember shipping country".into(),
                style: Style::Todo,
                issue_type: "Story".into(),
                assignee: None,
                changed: false,
            },
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_linked_issue_the_cache_does_not_hold_shows_its_statuss_app_wide_style() {
    let site = Site::new().await;
    let status = site.status_of("NW-1051").await;
    site.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1051'")
        .await;
    status_style_set_app(site.db(), status, Some(Style::Blocked))
        .await
        .unwrap();

    let links = site.related("NW-1042").await.links;

    assert_eq!(links[0].issue.id, None);
    assert_eq!(links[0].issue.style, Style::Blocked);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn two_links_to_the_same_cached_issue_both_resolve_to_it_whatever_the_keys_case() {
    let site = Site::new().await;
    let mut raw = site.raw_of("NW-1042").await;
    let mut second = raw["fields"]["issuelinks"][0].clone();
    second["id"] = serde_json::json!("99001");
    second["type"] = serde_json::json!({ "outward": "relates to", "inward": "relates to" });
    second["outwardIssue"]["key"] = serde_json::json!("nw-1051");
    raw["fields"]["issuelinks"]
        .as_array_mut()
        .unwrap()
        .push(second);
    let raw = raw.to_string();
    site.db()
        .write(move |tx, _| {
            tx.execute(
                "UPDATE cache.issue_body SET raw = ?1
                 WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')",
                [&raw],
            )?;
            Ok(())
        })
        .await
        .unwrap();

    let links = site.related("NW-1042").await.links;

    let blocked = site.id_of("NW-1051").await;
    let resolved: Vec<(&str, Option<&str>, &str)> = links
        .iter()
        .map(|l| {
            (
                l.relation.as_str(),
                l.issue.id.as_deref(),
                l.issue.key.as_str(),
            )
        })
        .collect();
    assert_eq!(
        resolved,
        [
            ("blocks", Some(blocked.as_str()), "NW-1051"),
            ("relates to", Some(blocked.as_str()), "NW-1051"),
        ]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_related_issues_serialize_with_camel_case_keys() {
    let site = Site::new().await;

    let value = serde_json::to_value(site.related("NW-1042").await).unwrap();

    assert_eq!(
        value["links"][0]["issue"]["issueType"],
        serde_json::json!("Story")
    );
    assert!(value["children"]["open"].is_array());
    assert!(value["children"]["done"].is_array());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn stale_comments_are_fetched_stored_and_then_fresh() {
    let site = Site::new().await;
    site.execute("UPDATE cache.issue SET updated_at = '2000-01-01T00:00:00.000Z'")
        .await;
    site.execute("UPDATE cache.issue SET comments_synced_at = NULL WHERE key = 'NW-1042'")
        .await;
    site.execute("DELETE FROM cache.comment WHERE issue_id = '101042'")
        .await;
    let fetches_before = site.comment_fetches("NW-1042");

    let first = site.sync_comments("NW-1042").await;
    let second = site.sync_comments("NW-1042").await;

    assert!(first);
    assert!(!second);
    assert_eq!(site.comment_fetches("NW-1042"), fetches_before + 1);
    assert_eq!(site.comment_count_in_cache("NW-1042").await, 4);
    assert_eq!(site.detail("NW-1042").await.comment_count, 4);
    assert_eq!(comment_times(&site.activity("NW-1042").await).len(), 4);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn comments_fetched_before_the_last_update_are_stale() {
    let site = Site::new().await;
    site.execute(
        "UPDATE cache.issue SET comments_synced_at = '2000-01-01T00:00:00.000Z'
         WHERE key = 'NW-1042'",
    )
    .await;

    assert!(site.sync_comments("NW-1042").await);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn fetching_replaces_the_cached_comments_and_the_count() {
    let site = Site::new().await;
    site.fake.add_comment(
        "NW-1042",
        demo::demo().users[0].clone(),
        "Liechtenstein rule is covered by a new test.",
    );
    site.execute("UPDATE cache.issue SET comments_synced_at = NULL WHERE key = 'NW-1042'")
        .await;

    assert!(site.sync_comments("NW-1042").await);

    assert_eq!(site.comment_count_in_cache("NW-1042").await, 5);
    assert_eq!(site.detail("NW-1042").await.comment_count, 5);
    assert_eq!(comment_times(&site.activity("NW-1042").await).len(), 5);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_gone_from_the_site_is_not_fetched() {
    let site = Site::new().await;
    site.execute(
        "UPDATE cache.issue SET gone = 1, comments_synced_at = NULL WHERE key = 'NW-1042'",
    )
    .await;
    let fetches_before = site.comment_fetches("NW-1042");

    assert!(!site.sync_comments("NW-1042").await);

    assert_eq!(site.comment_fetches("NW-1042"), fetches_before);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_unknown_issue_is_not_fetched() {
    let site = Site::new().await;
    let connection = site.ctx.settings.get().connection;

    let source = source_for(&site.ctx.access, &connection).unwrap();

    let fetched = issue_sync_comments(site.db(), source.as_ref(), "99999999".into())
        .await
        .unwrap();

    assert!(!fetched);
}

/// Collects what the database announces from now on.
fn watch(db: &Db) -> Arc<Mutex<Vec<Changes>>> {
    let announced = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&announced);
    db.set_notifier(Box::new(move |changes: &Changes| {
        sink.lock().unwrap().push(changes.clone());
    }));
    announced
}

fn only_ids(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn fetching_comments_identical_to_the_cached_ones_announces_nothing() {
    let site = Site::new().await;
    let stale = "UPDATE cache.issue SET comments_synced_at = NULL WHERE key = 'NW-1042'";
    site.execute(stale).await;
    assert!(site.sync_comments("NW-1042").await);
    site.execute(stale).await;
    let announced = watch(site.db());

    assert!(site.sync_comments("NW-1042").await);

    assert!(announced.lock().unwrap().is_empty());
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn fetching_changed_comments_announces_the_issue() {
    let site = Site::new().await;
    site.fake.add_comment(
        "NW-1042",
        demo::demo().users[0].clone(),
        "Liechtenstein rule is covered by a new test.",
    );
    site.execute("UPDATE cache.issue SET comments_synced_at = NULL WHERE key = 'NW-1042'")
        .await;
    let announced = watch(site.db());

    assert!(site.sync_comments("NW-1042").await);

    assert_eq!(
        *announced.lock().unwrap(),
        [Changes {
            issues: only_ids(&["101042"]),
            ..Changes::default()
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn changed_history_announces_only_the_issues_detail() {
    let site = Site::new().await;
    site.fake.set_changelog(
        "NW-1049",
        vec![entry(
            "2026-10-27T09:00:00.000+0100",
            "labels",
            "",
            "backend",
        )],
    );
    let announced = watch(site.db());

    assert!(site.sync_history("NW-1049").await);

    assert_eq!(
        *announced.lock().unwrap(),
        [Changes {
            details: only_ids(&["101049"]),
            ..Changes::default()
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn changed_web_links_announce_only_the_issues_detail() {
    let site = Site::new().await;
    let announced = watch(site.db());

    assert!(site.sync_web_links("NW-1042").await);

    assert_eq!(
        *announced.lock().unwrap(),
        [Changes {
            details: only_ids(&["101042"]),
            ..Changes::default()
        }]
    );
}

fn remote_link(id: u64, url: &str, title: Option<&str>) -> serde_json::Value {
    let mut object = serde_json::json!({ "url": url });
    if let Some(title) = title {
        object["title"] = title.into();
    }
    serde_json::json!({ "id": id, "object": object })
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn syncing_web_links_stores_the_issues_links_in_the_trackers_order() {
    let site = Site::new().await;
    assert_eq!(site.web_links("NW-1042").await, []);

    assert!(site.sync_web_links("NW-1042").await);

    assert_eq!(
        site.web_links("NW-1042").await,
        [
            WebLink {
                id: "70001".into(),
                url: "https://github.com/example/shop/pull/481".into(),
                title: "Validate DACH postcodes".into(),
                host: Some("github.com".into()),
                kind: WebLinkKind::PullRequest,
                reference: Some("shop#481".into()),
                openable: true,
            },
            WebLink {
                id: "70002".into(),
                url: "https://docs.example.com/checkout/postcode-rules".into(),
                title: "Postcode rules for the checkout".into(),
                host: Some("docs.example.com".into()),
                kind: WebLinkKind::Link,
                reference: None,
                openable: true,
            },
        ]
    );
    assert_eq!(site.web_links("NW-1038").await, []);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn other_web_links_leave_out_pull_requests_and_keep_the_trackers_order() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1042").await);

    let others = site.other_web_links("NW-1042").await;

    assert_eq!(
        others,
        [WebLink {
            id: "70002".into(),
            url: "https://docs.example.com/checkout/postcode-rules".into(),
            title: "Postcode rules for the checkout".into(),
            host: Some("docs.example.com".into()),
            kind: WebLinkKind::Link,
            reference: None,
            openable: true,
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_with_only_pull_requests_has_no_other_web_links() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1038").await);
    assert!(!site.web_links("NW-1038").await.is_empty());

    assert_eq!(site.other_web_links("NW-1038").await, []);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn syncing_unchanged_web_links_again_reports_no_change() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1042").await);
    let before = site.web_links("NW-1042").await;

    assert!(!site.sync_web_links("NW-1042").await);

    assert_eq!(site.web_links("NW-1042").await, before);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn changed_web_links_replace_the_cached_ones() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1042").await);
    site.fake.set_remote_links(
        "NW-1042",
        vec![
            remote_link(
                70_010,
                "https://gitlab.example.com/shop/store-api/-/merge_requests/58",
                Some("Cart totals from the Store API"),
            ),
            remote_link(
                70_001,
                "https://github.com/example/shop/pull/481",
                Some("Validate DACH postcodes"),
            ),
        ],
    );

    assert!(site.sync_web_links("NW-1042").await);

    let links = site.web_links("NW-1042").await;
    let ids: Vec<&str> = links.iter().map(|link| link.id.as_str()).collect();
    assert_eq!(ids, ["70010", "70001"]);
    assert_eq!(links[0].reference.as_deref(), Some("store-api#58"));
    assert!(!site.sync_web_links("NW-1042").await);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_pull_request_link_named_after_its_reference_shows_its_host_instead_of_the_name_twice() {
    let site = Site::new().await;
    site.fake.set_remote_links(
        "NW-1042",
        vec![remote_link(
            70_020,
            "https://github.com/example/shop/pull/512",
            Some("shop#512"),
        )],
    );

    assert!(site.sync_web_links("NW-1042").await);

    assert_eq!(
        site.web_links("NW-1042").await,
        [WebLink {
            id: "70020".into(),
            url: "https://github.com/example/shop/pull/512".into(),
            title: "shop#512".into(),
            host: Some("github.com".into()),
            kind: WebLinkKind::PullRequest,
            reference: None,
            openable: true,
        }]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn web_links_fetched_within_five_minutes_are_not_asked_for_again() {
    let site = Site::new().await;
    assert!(site.try_sync_web_links_at("NW-1042", 0).await.unwrap());
    let before = site.web_links("NW-1042").await;
    let fetches = site.web_link_fetches("NW-1042").await;
    site.fake.set_remote_links("NW-1042", vec![]);

    for minutes in [0, 1, 4] {
        assert!(
            !site
                .try_sync_web_links_at("NW-1042", minutes)
                .await
                .unwrap(),
            "{minutes} min"
        );
    }

    assert_eq!(site.web_link_fetches("NW-1042").await, fetches);
    assert_eq!(site.web_links("NW-1042").await, before);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn web_links_are_fetched_again_after_five_minutes_and_show_the_new_ones() {
    let site = Site::new().await;
    assert!(site.try_sync_web_links_at("NW-1042", 0).await.unwrap());
    let fetches = site.web_link_fetches("NW-1042").await;
    site.fake.set_remote_links(
        "NW-1042",
        vec![remote_link(
            70_010,
            "https://gitlab.example.com/shop/store-api/-/merge_requests/58",
            Some("Cart totals from the Store API"),
        )],
    );

    assert!(site.try_sync_web_links_at("NW-1042", 5).await.unwrap());

    assert_eq!(site.web_link_fetches("NW-1042").await, fetches + 1);
    let links = site.web_links("NW-1042").await;
    let ids: Vec<&str> = links.iter().map(|link| link.id.as_str()).collect();
    assert_eq!(ids, ["70010"]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_failed_web_link_fetch_does_not_count_as_a_fetch() {
    let site = Site::new().await;
    site.fake.fail_next(1, 500, None);
    assert!(site.try_sync_web_links_at("NW-1042", 0).await.is_err());
    let fetches = site.web_link_fetches("NW-1042").await;

    assert!(site.try_sync_web_links_at("NW-1042", 1).await.unwrap());

    assert_eq!(site.web_link_fetches("NW-1042").await, fetches + 1);
    assert_eq!(site.web_links("NW-1042").await.len(), 2);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn web_links_removed_on_the_site_are_removed_from_the_cache() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1042").await);
    site.fake.set_remote_links("NW-1042", vec![]);

    assert!(site.sync_web_links("NW-1042").await);

    assert_eq!(site.web_links("NW-1042").await, []);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_failed_web_link_fetch_keeps_the_cached_links() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1042").await);
    let before = site.web_links("NW-1042").await;
    site.fake.set_remote_links("NW-1042", vec![]);
    site.fake.fail_next(1, 500, None);

    let err = site.try_sync_web_links("NW-1042").await.unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Internal);
    assert_eq!(site.web_links("NW-1042").await, before);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_offline_site_fails_the_web_link_fetch_and_keeps_the_cached_links() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1042").await);
    let before = site.web_links("NW-1042").await;
    site.fake.go_offline().await;

    let err = site.try_sync_web_links("NW-1042").await.unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Offline);
    assert_eq!(site.web_links("NW-1042").await, before);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn web_links_of_an_unknown_issue_are_not_fetched() {
    let site = Site::new().await;
    let connection = site.ctx.settings.get().connection;
    let source = source_for(&site.ctx.access, &connection).unwrap();
    let fetches_before = site.fake.paths().len();

    let changed = issue_sync_web_links(site.db(), source.as_ref(), "99999999".into(), viewer().now)
        .await
        .unwrap();

    assert!(!changed);
    assert_eq!(site.fake.paths().len(), fetches_before);
    assert_eq!(
        issue_web_links(site.db(), "99999999".into()).await.unwrap(),
        []
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn web_links_of_an_issue_gone_from_the_site_are_not_fetched() {
    let site = Site::new().await;
    site.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1042'")
        .await;

    assert!(!site.sync_web_links("NW-1042").await);

    assert_eq!(site.web_links("NW-1042").await, []);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_web_link_without_a_title_shows_its_address_and_one_without_an_address_is_left_out() {
    let site = Site::new().await;
    site.fake.set_remote_links(
        "NW-1042",
        vec![
            remote_link(1, "https://example.com/untitled", None),
            remote_link(2, "https://example.com/blank", Some("  ")),
            remote_link(3, "", Some("No address")),
            remote_link(4, "https://example.com/named", Some("Named")),
        ],
    );

    assert!(site.sync_web_links("NW-1042").await);

    let shown: Vec<(&str, String)> = vec![
        ("1", "https://example.com/untitled".into()),
        ("2", "https://example.com/blank".into()),
        ("4", "Named".into()),
    ];
    let links = site.web_links("NW-1042").await;
    let found: Vec<(&str, String)> = links
        .iter()
        .map(|link| (link.id.as_str(), link.title.clone()))
        .collect();
    assert_eq!(found, shown);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn web_links_that_are_not_https_are_listed_but_not_openable() {
    let site = Site::new().await;
    site.fake.set_remote_links(
        "NW-1042",
        vec![
            remote_link(1, "http://wiki.example.com/postcodes", Some("Wiki")),
            remote_link(2, "javascript:alert(1)", Some("Script")),
        ],
    );

    assert!(site.sync_web_links("NW-1042").await);

    let links = site.web_links("NW-1042").await;
    let found: Vec<(Option<&str>, bool)> = links
        .iter()
        .map(|link| (link.host.as_deref(), link.openable))
        .collect();
    assert_eq!(found, [(Some("wiki.example.com"), false), (None, false)]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn forgetting_an_issue_drops_its_web_links() {
    let site = Site::new().await;
    assert!(site.sync_web_links("NW-1042").await);
    let id = site.id_of("NW-1042").await;
    site.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1042'")
        .await;
    let count = format!("SELECT COUNT(*) FROM cache.remote_link WHERE issue_id = '{id}'");
    assert_eq!(site.count_rows(count.clone()).await, 2);

    issue_forget(site.db(), id).await.unwrap();

    assert_eq!(site.count_rows(count).await, 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_filled_custom_field_is_not_listed_until_it_is_opted_in_for_the_issue_view() {
    let site = Site::new().await;

    assert_eq!(site.detail("NW-1042").await.custom, []);

    field_choice_set(site.db(), REVIEWER.into(), true, false)
        .await
        .unwrap();
    site.resync().await;
    assert_eq!(site.detail("NW-1042").await.custom, []);

    field_choice_set(site.db(), REVIEWER.into(), false, true)
        .await
        .unwrap();
    let ids: Vec<String> = site
        .detail("NW-1042")
        .await
        .custom
        .into_iter()
        .map(|f| f.id)
        .collect();
    assert_eq!(ids, [REVIEWER]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_opted_in_custom_fields_an_issue_fills_are_listed_by_name() {
    let site = Site::new().await;
    site.opt_in(&[REVIEWER, "customfield_10016"]).await;

    let detail = site.detail("NW-1042").await;

    let found: Vec<(&str, &str)> = detail
        .custom
        .iter()
        .map(|f| (f.id.as_str(), f.name.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            (REVIEWER, "Reviewer"),
            ("customfield_10016", "Story points")
        ]
    );
    assert_eq!(detail.custom[0].value, Some(Cell::Person(marta())));
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_field_the_space_hides_from_the_detail_is_left_out_of_its_issues() {
    let site = Site::new().await;
    site.opt_in(&[REVIEWER, "customfield_10016"]).await;

    for (visibility, listed) in [
        (FieldVisibility::HiddenInDetail, false),
        (FieldVisibility::Hidden, false),
        (FieldVisibility::HiddenInList, true),
        (FieldVisibility::Visible, true),
    ] {
        space_set_field(site.db(), NW_PROJECT_ID.into(), REVIEWER.into(), visibility)
            .await
            .unwrap();

        let detail = site.detail("NW-1042").await;

        assert_eq!(
            detail.custom.iter().any(|f| f.id == REVIEWER),
            listed,
            "{visibility:?}"
        );
        assert!(
            detail.custom.iter().any(|f| f.id == "customfield_10016"),
            "{visibility:?}"
        );
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_issue_that_fills_no_custom_field_lists_none_even_with_fields_opted_in() {
    let site = Site::new().await;
    site.opt_in(&[REVIEWER, "customfield_10016"]).await;

    assert_eq!(site.detail("NW-1056").await.custom, []);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_bug_lists_its_template_rich_text_fields_with_html_rendered_from_their_adf() {
    let site = Site::new().await;
    site.opt_in(&["customfield_10080", "customfield_10081"])
        .await;
    let custom: serde_json::Value = serde_json::from_str(
        &site
            .db()
            .read(|conn| {
                Ok(conn.query_row(
                    "SELECT custom FROM cache.issue WHERE key = 'NW-1038'",
                    [],
                    |r| r.get::<_, String>(0),
                )?)
            })
            .await
            .unwrap(),
    )
    .unwrap();
    let html = |id: &str| {
        taskboard_lib::adf::to_html(&custom[id], &taskboard_lib::adf::Media::NONE).unwrap()
    };

    let detail = site.detail("NW-1038").await;

    let rich: Vec<&CustomField> = detail.custom.iter().filter(|f| f.html.is_some()).collect();
    assert_eq!(
        rich,
        [
            &CustomField {
                id: "customfield_10081".into(),
                name: "Acceptance criteria".into(),
                value: None,
                html: Some(html("customfield_10081")),
            },
            &CustomField {
                id: "customfield_10080".into(),
                name: "Steps to reproduce".into(),
                value: None,
                html: Some(html("customfield_10080")),
            },
        ]
    );
    assert!(
        site.detail("NW-1042")
            .await
            .custom
            .iter()
            .all(|f| f.html.is_none())
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_custom_column_shows_up_in_the_detail_with_its_name_and_value() {
    let site = Site::new().await;
    site.show_reviewer_column().await;

    let detail = site.detail("NW-1042").await;

    assert_eq!(
        detail.custom[0],
        CustomField {
            id: REVIEWER.into(),
            name: "Reviewer".into(),
            value: Some(Cell::Person(marta())),
            html: None,
        }
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn fetched_history_shows_in_the_activity_newest_first_with_authors_among_the_comments() {
    let site = Site::new().await;
    assert_eq!(site.changes("NW-1042").await, []);

    assert!(site.sync_history("NW-1042").await);

    let items = site.activity("NW-1042").await;
    let times: Vec<&str> = items
        .iter()
        .map(|item| match item {
            ActivityItem::Comment { at, .. } | ActivityItem::Change { at, .. } => at.as_str(),
        })
        .collect();
    assert_eq!(items.len(), 15);
    assert_eq!(comment_times(&items).len(), 4);
    assert!(times.is_sorted_by(|a, b| a >= b), "{times:?}");
    let changes = site.changes("NW-1042").await;
    assert_eq!(
        parts(&changes[0]),
        (
            "status",
            status("In Review", Style::Review),
            status("In Progress", Style::Progress),
            Some(marta()),
        )
    );
    assert!(
        matches!(&changes[0], ActivityItem::Change { at, .. } if at == "2026-10-28T10:41:00.000Z"),
        "{changes:?}"
    );
    assert_eq!(
        parts(&changes[2]),
        (
            "status",
            status("To Do", Style::Todo),
            status("In Progress", Style::Progress),
            Some(alex()),
        )
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn history_fields_are_named_and_valued_as_the_activity_shows_them() {
    let site = Site::new().await;
    assert!(site.sync_history("NW-1042").await);
    let changes = site.changes("NW-1042").await;

    for (field, expected) in [
        (
            "status",
            vec![
                (
                    status("In Review", Style::Review),
                    status("In Progress", Style::Progress),
                ),
                (
                    status("In Progress", Style::Progress),
                    status("In Review", Style::Review),
                ),
                (
                    status("To Do", Style::Todo),
                    status("In Progress", Style::Progress),
                ),
            ],
        ),
        ("assignee", vec![(None, Some(ChangeValue::Person(alex())))]),
        ("priority", vec![(text("Medium"), text("High"))]),
        (
            "due_date",
            vec![
                (text("2026-11-06"), text("2026-10-30")),
                (None, text("2026-11-06")),
            ],
        ),
        ("Fix Version", vec![(None, text("2.4.0"))]),
        ("Sprint", vec![(None, text("Sprint 22"))]),
        ("labels", vec![(None, text("frontend"))]),
        ("description", vec![(None, None)]),
    ] {
        assert_eq!(of_field(&changes, field), expected, "{field}");
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_summary_change_shows_both_texts() {
    let site = Site::new().await;
    assert!(site.sync_history("NW-1047").await);

    assert_eq!(
        of_field(&site.changes("NW-1047").await, "summary"),
        [(
            text("Cart totals via Store API"),
            text("Migrate cart totals to the Store API")
        )]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_value_over_120_characters_is_left_out_and_one_of_120_stays() {
    let site = Site::new().await;
    let long = "a".repeat(121);
    let limit = "b".repeat(120);
    site.fake.set_changelog(
        "NW-1049",
        vec![
            entry("2026-10-27T09:00:00.000+0100", "summary", "Short", &long),
            entry("2026-10-28T09:00:00.000+0100", "summary", "Short", &limit),
        ],
    );

    assert!(site.sync_history("NW-1049").await);

    let changes = site.changes("NW-1049").await;
    assert_eq!(
        changes.iter().map(parts).collect::<Vec<_>>(),
        [
            (
                "summary",
                text("Short"),
                Some(ChangeValue::Text(limit)),
                Some(alex())
            ),
            ("summary", None, None, Some(alex())),
        ]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn history_fetched_within_five_minutes_is_not_asked_for_again() {
    let site = Site::new().await;
    assert!(site.try_sync_history_at("NW-1042", 0).await.unwrap());
    let before = site.activity("NW-1042").await;
    let fetches = site.history_fetches("NW-1042").await;
    site.fake.set_changelog("NW-1042", vec![]);

    for minutes in [0, 1, 4] {
        assert!(
            !site.try_sync_history_at("NW-1042", minutes).await.unwrap(),
            "{minutes} min"
        );
    }

    assert_eq!(site.history_fetches("NW-1042").await, fetches);
    assert_eq!(site.activity("NW-1042").await, before);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn unchanged_history_fetched_again_after_five_minutes_reports_no_change() {
    let site = Site::new().await;
    assert!(site.try_sync_history_at("NW-1042", 0).await.unwrap());
    let before = site.activity("NW-1042").await;
    let fetches = site.history_fetches("NW-1042").await;

    assert!(!site.try_sync_history_at("NW-1042", 5).await.unwrap());

    assert_eq!(site.history_fetches("NW-1042").await, fetches + 1);
    assert_eq!(site.activity("NW-1042").await, before);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn changed_history_replaces_the_cached_one_after_five_minutes() {
    let site = Site::new().await;
    assert!(site.try_sync_history_at("NW-1042", 0).await.unwrap());
    site.fake.set_changelog(
        "NW-1042",
        vec![entry(
            "2026-10-28T11:00:00.000+0100",
            "labels",
            "frontend",
            "frontend backend",
        )],
    );

    assert!(site.try_sync_history_at("NW-1042", 5).await.unwrap());

    let changes = site.changes("NW-1042").await;
    assert_eq!(
        changes.iter().map(parts).collect::<Vec<_>>(),
        [(
            "labels",
            text("frontend"),
            text("frontend backend"),
            Some(alex())
        )]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn history_at_or_after_a_synced_change_replaces_it_and_brings_the_author() {
    let site = Site::new().await;
    site.fake.set_now(later());
    site.fake
        .edit_issue("NW-1044", |fields| fields["status"] = done_status());
    site.resync().await;
    site.execute("UPDATE cache.issue SET history_synced_at = NULL WHERE key = 'NW-1044'")
        .await;
    let from_the_sync = site.changes("NW-1044").await;
    assert_eq!(
        from_the_sync.iter().map(parts).collect::<Vec<_>>(),
        [(
            "status",
            status("In Review", Style::Review),
            status("Done", Style::Done),
            None
        )]
    );

    for created in [
        "2026-10-28T14:00:00.000+0100",
        "2026-10-28T14:30:00.000+0100",
    ] {
        site.fake
            .set_changelog("NW-1044", vec![entry(created, "labels", "", "backend")]);

        assert!(site.sync_history("NW-1044").await, "{created}");

        let changes = site.changes("NW-1044").await;
        assert_eq!(
            changes.iter().map(parts).collect::<Vec<_>>(),
            [("labels", None, text("backend"), Some(alex()))],
            "{created}"
        );
    }
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_synced_change_newer_than_the_history_still_shows_without_an_author() {
    let site = Site::new().await;
    site.fake.set_now(later());
    site.fake
        .edit_issue("NW-1044", |fields| fields["status"] = done_status());
    site.resync().await;
    site.execute("UPDATE cache.issue SET history_synced_at = NULL WHERE key = 'NW-1044'")
        .await;
    site.fake.set_changelog(
        "NW-1044",
        vec![entry(
            "2026-10-28T12:00:00.000+0100",
            "labels",
            "",
            "backend",
        )],
    );

    assert!(site.sync_history("NW-1044").await);

    let changes = site.changes("NW-1044").await;
    assert_eq!(
        changes.iter().map(parts).collect::<Vec<_>>(),
        [
            (
                "status",
                status("In Review", Style::Review),
                status("Done", Style::Done),
                None
            ),
            ("labels", None, text("backend"), Some(alex())),
        ]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_created_change_stays_when_the_history_is_newer() {
    let site = Site::new().await;
    site.fake.set_now(later());
    let key = site
        .fake
        .add_issue("NW-1055", "NW", "Order confirmation email: shipping notice");
    site.resync().await;
    site.fake.set_changelog(
        &key,
        vec![entry(
            "2026-10-28T14:30:00.000+0100",
            "summary",
            "Old",
            "New",
        )],
    );

    assert!(site.sync_history(&key).await);

    let changes = site.changes(&key).await;
    let fields: Vec<&str> = changes.iter().map(|item| parts(item).0).collect();
    assert_eq!(fields, ["summary", "created"]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn fetching_history_does_not_make_a_seen_issue_unread() {
    let site = Site::new().await;
    site.execute("UPDATE issue_seen SET seen_at = '2026-10-28T10:00:00.000Z'")
        .await;
    assert_eq!(site.db().read(inbox::count).await.unwrap(), 0);

    assert!(site.sync_history("NW-1042").await);

    let detail = site.detail("NW-1042").await;
    assert!(!detail.unread);
    assert!(detail.since.is_none());
    assert_eq!(site.db().read(inbox::count).await.unwrap(), 0);
    assert_eq!(fresh_flags(&site.changes("NW-1042").await), [false; 11]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn history_items_after_the_seen_time_are_fresh_while_the_issue_is_unseen() {
    let site = Site::new().await;
    site.execute(
        "UPDATE issue_seen SET seen_at = '2026-10-26T12:00:00.000Z'
         WHERE issue_id = (SELECT id FROM cache.issue WHERE key = 'NW-1042')",
    )
    .await;
    site.execute(
        "INSERT INTO cache.issue_change (issue_id, field, old_value, new_value, changed_at)
         SELECT id, 'comment_added', '4', '5', '2026-10-26T13:00:00.000Z'
         FROM cache.issue WHERE key = 'NW-1042'",
    )
    .await;
    assert!(site.sync_history("NW-1042").await);

    let changes = site.changes("NW-1042").await;

    let mut expected = vec![true, true];
    expected.extend([false; 9]);
    assert_eq!(fresh_flags(&changes), expected);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn history_of_an_issue_gone_from_the_site_is_not_fetched() {
    let site = Site::new().await;
    site.execute("UPDATE cache.issue SET gone = 1 WHERE key = 'NW-1042'")
        .await;
    let fetches = site.history_fetches("NW-1042").await;

    assert!(!site.sync_history("NW-1042").await);

    assert_eq!(site.history_fetches("NW-1042").await, fetches);
    assert_eq!(site.changes("NW-1042").await, []);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn history_of_an_unknown_issue_is_not_fetched() {
    let site = Site::new().await;
    let connection = site.ctx.settings.get().connection;
    let source = source_for(&site.ctx.access, &connection).unwrap();
    let requests = site.fake.paths().len();

    let changed = issue_sync_history(site.db(), source.as_ref(), "99999999".into(), viewer().now)
        .await
        .unwrap();

    assert!(!changed);
    assert_eq!(site.fake.paths().len(), requests);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_history_longer_than_a_page_arrives_whole() {
    let site = Site::new().await;
    site.fake.set_page_size(2);

    assert!(site.sync_history("NW-1042").await);

    let changes = site.changes("NW-1042").await;
    assert_eq!(changes.len(), 11);
    assert_eq!(of_field(&changes, "status").len(), 3, "{changes:?}");
    assert_eq!(
        of_field(&changes, "priority"),
        [(text("Medium"), text("High"))]
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_failed_history_fetch_keeps_the_cached_history() {
    let site = Site::new().await;
    assert!(site.sync_history("NW-1042").await);
    let before = site.activity("NW-1042").await;
    site.fake.set_changelog("NW-1042", vec![]);
    site.fake.fail_next(1, 500, None);

    let err = site.try_sync_history("NW-1042").await.unwrap_err();

    assert_eq!(err.kind(), ErrorKind::Internal);
    assert_eq!(site.activity("NW-1042").await, before);
}

fn parts(
    item: &ActivityItem,
) -> (
    &str,
    Option<ChangeValue>,
    Option<ChangeValue>,
    Option<Person>,
) {
    match item {
        ActivityItem::Change {
            field,
            from,
            to,
            author,
            ..
        } => (field.as_str(), from.clone(), to.clone(), author.clone()),
        ActivityItem::Comment { .. } => panic!("expected a change, got {item:?}"),
    }
}

fn of_field(
    items: &[ActivityItem],
    field: &str,
) -> Vec<(Option<ChangeValue>, Option<ChangeValue>)> {
    items
        .iter()
        .map(parts)
        .filter(|(name, ..)| *name == field)
        .map(|(_, from, to, _)| (from, to))
        .collect()
}

fn text(value: &str) -> Option<ChangeValue> {
    Some(ChangeValue::Text(value.into()))
}

fn status(name: &str, style: Style) -> Option<ChangeValue> {
    Some(ChangeValue::Status {
        name: name.into(),
        style,
    })
}

/// A changelog entry by the demo account with one changed field.
fn entry(created: &str, field: &str, from: &str, to: &str) -> serde_json::Value {
    let author = demo::demo()
        .users
        .iter()
        .find(|u| u["accountId"] == ME_ACCOUNT_ID)
        .cloned()
        .expect("Alex is a demo user");
    serde_json::json!({
        "id": "90001",
        "author": author,
        "created": created,
        "items": [{
            "field": field,
            "fieldtype": "jira",
            "fieldId": field,
            "from": null,
            "fromString": from,
            "to": null,
            "toString": to,
        }],
    })
}

fn fresh_flags(items: &[ActivityItem]) -> Vec<bool> {
    items
        .iter()
        .filter_map(|item| match item {
            ActivityItem::Change { fresh, .. } => Some(*fresh),
            ActivityItem::Comment { .. } => None,
        })
        .collect()
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_custom_field_the_issue_leaves_empty_is_not_listed() {
    let site = Site::new().await;
    site.show_reviewer_column().await;

    let detail = site.detail("NW-1049").await;

    assert!(detail.custom.iter().all(|f| f.id != REVIEWER));
}

const LISTED_PDF_BYTES: usize = 1_240_000;

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_attachment_is_downloaded_into_its_id_folder_under_its_name() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "release-notes.pdf").await;

    let path = site
        .open_attachment(root.path(), &issue, &id)
        .await
        .unwrap();

    assert_eq!(path, root.path().join(&id).join("release-notes.pdf"));
    let bytes = fs::read(&path).unwrap();
    assert!(bytes.starts_with(b"%PDF-"));
    assert_eq!(bytes, demo::demo().attachment_files[&id].1);
    assert_eq!(site.attachment_downloads(), 1);
    let download = site
        .fake
        .requests()
        .into_iter()
        .find(|r| r.path.contains("attachment/content"))
        .unwrap();
    assert_eq!(
        download.path,
        format!("/rest/api/3/attachment/content/{id}")
    );
    assert_eq!(download.query_value("redirect"), Some("false"));
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_file_of_the_listed_size_is_returned_without_asking_the_site_again() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "release-notes.pdf").await;
    let expected = root.path().join(&id).join("release-notes.pdf");
    fs::create_dir_all(expected.parent().unwrap()).unwrap();
    fs::write(&expected, vec![0u8; LISTED_PDF_BYTES]).unwrap();

    let path = site
        .open_attachment(root.path(), &issue, &id)
        .await
        .unwrap();

    assert_eq!(path, expected);
    assert_eq!(site.attachment_downloads(), 0);
    assert_eq!(fs::read(&path).unwrap(), vec![0u8; LISTED_PDF_BYTES]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_file_of_another_size_is_downloaded_again_and_replaced() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "release-notes.pdf").await;
    let stale = root.path().join(&id).join("release-notes.pdf");
    fs::create_dir_all(stale.parent().unwrap()).unwrap();
    fs::write(&stale, b"half a down").unwrap();

    let path = site
        .open_attachment(root.path(), &issue, &id)
        .await
        .unwrap();

    assert_eq!(path, stale);
    assert_eq!(
        fs::read(&path).unwrap(),
        demo::demo().attachment_files[&id].1
    );
    assert_eq!(site.attachment_downloads(), 1);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_attachment_the_issue_does_not_list_is_not_found_and_not_downloaded() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let other_issue_attachment = site.attachment_id("NW-1042", "screenshot-login.png").await;

    for id in ["99999", "", "..", other_issue_attachment.as_str()] {
        let err = site
            .open_attachment(root.path(), &issue, id)
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound, "{id:?}");
    }
    assert_eq!(site.attachment_downloads(), 0);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn concurrent_asks_for_one_attachment_download_it_once_and_leave_no_partial_file() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "release-notes.pdf").await;
    let size = demo::demo().attachment_files[&id].1.len() as u64;
    site.list_attachment_size("NW-1020", &id, size).await;

    let (first, second) = tokio::join!(
        site.open_attachment(root.path(), &issue, &id),
        site.open_attachment(root.path(), &issue, &id),
    );

    let (first, second) = (first.unwrap(), second.unwrap());
    assert_eq!(first, second);
    assert_eq!(
        fs::read(&first).unwrap(),
        demo::demo().attachment_files[&id].1
    );
    assert_eq!(site.attachment_downloads(), 1);
    let names: Vec<String> = fs::read_dir(first.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["release-notes.pdf"]);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_attachment_of_an_unknown_issue_is_not_found() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let id = site.attachment_id("NW-1020", "release-notes.pdf").await;

    let err = site
        .open_attachment(root.path(), "99999999", &id)
        .await
        .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert_eq!(site.attachment_downloads(), 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_attached_png_is_returned_as_its_file_bytes() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "checkout-flow.png").await;

    let image = site
        .inline_image(root.path(), &issue, &id)
        .await
        .unwrap()
        .expect("an image");

    assert_eq!(image.bytes, demo::demo().attachment_files[&id].1);
    assert_eq!(site.attachment_downloads(), 1);
    let response = image_response(Ok(Some(image)));
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(response.body(), &demo::demo().attachment_files[&id].1);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_image_of_another_issue_is_not_found_and_not_downloaded() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let other = site.attachment_id("NW-1042", "screenshot-login.png").await;

    let err = site
        .inline_image(root.path(), &issue, &other)
        .await
        .unwrap_err();

    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert_eq!(site.attachment_downloads(), 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_attachment_that_is_not_an_image_gives_none_without_a_download() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "release-notes.pdf").await;

    let image = site.inline_image(root.path(), &issue, &id).await.unwrap();

    assert_eq!(image, None);
    assert_eq!(site.attachment_downloads(), 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_file_quick_look_already_downloaded_is_reused_for_the_image() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "checkout-flow.png").await;
    let bytes = demo::demo().attachment_files[&id].1.clone();
    site.list_attachment_size("NW-1020", &id, bytes.len() as u64)
        .await;
    let path = root.path().join(&id).join("checkout-flow.png");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, &bytes).unwrap();

    let image = site
        .inline_image(root.path(), &issue, &id)
        .await
        .unwrap()
        .expect("an image");

    assert_eq!(image.bytes, bytes);
    assert_eq!(site.attachment_downloads(), 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn a_second_ask_for_the_same_image_reuses_the_downloaded_file() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "checkout-flow.png").await;
    let size = demo::demo().attachment_files[&id].1.len() as u64;
    site.list_attachment_size("NW-1020", &id, size).await;

    let first = site.inline_image(root.path(), &issue, &id).await.unwrap();
    let second = site.inline_image(root.path(), &issue, &id).await.unwrap();

    assert!(first.is_some());
    assert_eq!(second, first);
    assert_eq!(site.attachment_downloads(), 1);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn an_image_listed_over_ten_megabytes_gives_none_without_a_download() {
    let site = Site::new().await;
    let root = tempfile::tempdir().unwrap();
    let issue = site.id_of("NW-1020").await;
    let id = site.attachment_id("NW-1020", "checkout-flow.png").await;
    site.list_attachment_size("NW-1020", &id, MAX_INLINE_IMAGE_BYTES + 1)
        .await;

    let image = site.inline_image(root.path(), &issue, &id).await.unwrap();

    assert_eq!(image, None);
    assert_eq!(site.attachment_downloads(), 0);
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_demo_description_shows_its_screenshot_as_a_placeholder_with_the_image_size() {
    let site = Site::new().await;
    let id = site.attachment_id("NW-1042", "screenshot-login.png").await;

    let html = site
        .detail("NW-1042")
        .await
        .description_html
        .expect("a description");

    assert!(
        html.contains(&format!(
            "<img data-attachment-id=\"{id}\" alt=\"screenshot-login.png\" width=\"240\" height=\"120\">"
        )),
        "{html}"
    );
}

#[tokio::test]
#[ignore = "syncs the demo site into a temp database"]
async fn the_demo_comment_shows_its_attached_image_as_a_placeholder() {
    let site = Site::new().await;
    let id = site.attachment_id("NW-1020", "checkout-flow.png").await;
    let activity = site.activity("NW-1020").await;

    let placeholder = format!(
        "<img data-attachment-id=\"{id}\" alt=\"checkout-flow.png\" width=\"240\" height=\"120\">"
    );
    assert!(
        comment_htmls(&activity)
            .into_iter()
            .flatten()
            .any(|html| html.contains(&placeholder)),
        "{:?}",
        comment_htmls(&activity)
    );
}
