//! A view's rows on the demo site synced from the in-process fake Jira into a temp database: grouping, sort,
//! narrowing, custom columns, status style overrides and the columns catalog.

use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use tempfile::TempDir;

use taskboard_lib::activity::{issue_previewed, issue_viewed};
use taskboard_lib::connection::{
    ConnectionInput, JiraAccess, fetch_versions, refresh_projects, save, track_project,
};
use taskboard_lib::db::Db;
use taskboard_lib::error::ErrorKind;
use taskboard_lib::field_choice::field_choice_set;
use taskboard_lib::filter::{Condition, Field, Filter, Op, Value};
use taskboard_lib::jira::{Limiter, TokenKind};
use taskboard_lib::lists::{
    SidebarTree, SpaceUpdate, Viewer, list_conditions, list_create, sidebar_tree, space_update,
};
use taskboard_lib::me_mode::{MeMatch, MeRule};
use taskboard_lib::secrets::MemorySecrets;
use taskboard_lib::status_style::{Style, status_style_set, status_styles_list};
use taskboard_lib::store::settings::SettingsStore;
use taskboard_lib::sync::{Emit, SyncContext, full_sync};
use taskboard_lib::team::Me;
use taskboard_lib::test_support::demo::{DEMO_NOW, ME_EMAIL};
use taskboard_lib::test_support::fake_jira::{DEMO_TOKEN, FakeJira};
use taskboard_lib::test_support::temp_config_dir;
use taskboard_lib::views::groups::{Group, GroupMark};
use taskboard_lib::views::rows::{Cell, Row};
use taskboard_lib::views::{
    BoardColumn, BoardData, GroupBy, Narrowing, Sort, SortBy, SubtaskMode, ViewData,
    columns_catalogue, view_board, view_people, view_rows, view_set_column_collapsed,
    view_set_columns, view_set_filter, view_set_group, view_set_sort, view_set_subtasks, views_of,
};

const ME_ACCOUNT_ID: &str = "712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e01";
const REVIEWER: &str = "customfield_10071";
const STORY_POINTS: &str = "customfield_10016";
const PROJECT_IDS: [&str; 5] = ["10001", "10002", "10003", "10004", "10005"];
const NW: &str = "10001";

async fn opt_in(db: &Db, fields: &[&str]) {
    for id in fields {
        field_choice_set(db, id.to_string(), true, true)
            .await
            .unwrap();
    }
}

fn viewer() -> Viewer {
    Viewer {
        me: Some(ME_ACCOUNT_ID.into()),
        time_zone: Some("Europe/Berlin".into()),
        now: DEMO_NOW.parse::<DateTime<Utc>>().unwrap(),
    }
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 28).unwrap()
}

async fn query<T: Send + 'static>(
    db: &Db,
    sql: impl Into<String>,
    map: fn(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
) -> Vec<T> {
    let sql = sql.into();
    db.read(move |conn| {
        let mut statement = conn.prepare(&sql)?;
        let found = statement
            .query_map([], map)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(found)
    })
    .await
    .unwrap()
}

async fn number(db: &Db, sql: impl Into<String>) -> i64 {
    query(db, sql, |row| row.get::<_, i64>(0)).await[0]
}

async fn text(db: &Db, sql: impl Into<String>) -> String {
    query(db, sql, |row| row.get::<_, String>(0))
        .await
        .remove(0)
}

async fn strings(db: &Db, sql: impl Into<String>) -> Vec<String> {
    query(db, sql, |row| row.get::<_, String>(0)).await
}

struct Site {
    _fake: FakeJira,
    _dir: TempDir,
    ctx: SyncContext,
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
            today(),
        )
        .await
        .unwrap();
        let client = fake.client(TokenKind::Classic);
        refresh_projects(&ctx.db, &client).await.unwrap();
        for id in PROJECT_IDS {
            fetch_versions(&ctx.db, &client, id.into()).await.unwrap();
            track_project(&ctx.db, id.into(), true).await.unwrap();
        }
        let site = Self {
            _fake: fake,
            _dir: dir,
            ctx,
        };
        site.sync().await;
        site
    }

    async fn sync(&self) {
        let emit: Emit = Arc::new(|_| {});
        full_sync(&self.ctx, &*emit).await.unwrap();
    }

    fn db(&self) -> &Db {
        &self.ctx.db
    }

    async fn tree(&self) -> SidebarTree {
        sidebar_tree(self.db(), viewer()).await.unwrap()
    }

    async fn everything(&self) -> i64 {
        number(
            self.db(),
            "SELECT id FROM filter_list WHERE kind = 'everything'",
        )
        .await
    }

    async fn nw_space(&self) -> i64 {
        number(
            self.db(),
            format!("SELECT id FROM filter_list WHERE kind = 'space' AND project_id = '{NW}'"),
        )
        .await
    }

    /// The level's first view (the default tab).
    async fn first_view(&self, list: i64) -> i64 {
        views_of(self.db(), list).await.unwrap()[0].id
    }

    async fn data(&self, list: i64, view: i64, narrowing: Narrowing) -> ViewData {
        view_rows(self.db(), viewer(), list, view, narrowing)
            .await
            .unwrap()
    }

    /// The Website relaunch Space and its default view.
    async fn nw(&self) -> (i64, i64) {
        let space = self.nw_space().await;
        (space, self.first_view(space).await)
    }

    async fn nw_data(&self, narrowing: Narrowing) -> ViewData {
        let (space, view) = self.nw().await;
        self.data(space, view, narrowing).await
    }

    async fn issue_id(&self, key: &str) -> String {
        text(
            self.db(),
            format!("SELECT id FROM cache.issue WHERE key = '{key}'"),
        )
        .await
    }
}

fn narrowing_text(text: &str) -> Narrowing {
    Narrowing {
        text: text.into(),
        ..Narrowing::default()
    }
}

const JONAS_ACCOUNT_ID: &str = "712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e02";

fn narrowing_person(account_id: &str) -> Narrowing {
    Narrowing {
        person: Some(account_id.into()),
        ..Narrowing::default()
    }
}

fn is_assigned_to(row: &Row, account_id: &str) -> bool {
    row.assignees.first().map(|p| p.account_id.as_str()) == Some(account_id)
}

fn style_of(group: &Group) -> Option<Style> {
    match &group.mark {
        Some(GroupMark::Status { style }) => Some(*style),
        _ => None,
    }
}

fn row_of<'a>(data: &'a ViewData, key: &str) -> &'a Row {
    data.rows
        .values()
        .find(|row| row.key == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

fn sorted_keys(data: &ViewData) -> Vec<String> {
    let mut keys: Vec<String> = data.rows.values().map(|row| row.key.clone()).collect();
    keys.sort();
    keys
}

fn issue_number(key: &str) -> u64 {
    key.rsplit_once('-').unwrap().1.parse().unwrap()
}

fn group_keys(data: &ViewData, group: &Group) -> Vec<String> {
    group
        .row_ids
        .iter()
        .map(|id| data.rows[id].key.clone())
        .collect()
}

fn assert_consistent(data: &ViewData) {
    let mut seen = 0;
    for group in &data.groups {
        assert_eq!(group.count, group.row_ids.len(), "{}", group.label);
        for id in &group.row_ids {
            assert!(data.rows.contains_key(id), "{id} in {}", group.label);
        }
        seen += group.count;
    }
    assert_eq!(seen, data.rows.len());
}

mod grouping {
    use super::*;

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_space_view_by_status_orders_groups_by_style_and_collapses_only_done() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        assert_eq!(data.group_by, GroupBy::Status);
        assert_consistent(&data);
        let styles: Vec<Style> = data
            .groups
            .iter()
            .map(|g| style_of(g).expect("a status mark"))
            .collect();
        assert!(styles.windows(2).all(|w| w[0] <= w[1]), "{styles:?}");
        let mut distinct = styles.clone();
        distinct.dedup();
        assert_eq!(
            distinct,
            [
                Style::Progress,
                Style::Review,
                Style::Blocked,
                Style::Todo,
                Style::Done
            ]
        );
        for group in &data.groups {
            assert_eq!(
                group.collapsed_by_default,
                style_of(group) == Some(Style::Done),
                "{}",
                group.label
            );
        }
        assert!(data.groups.iter().any(|g| g.collapsed_by_default));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_groups_of_a_space_hold_every_issue_of_the_project_whatever_its_type() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        let in_cache = number(
            site.db(),
            format!("SELECT COUNT(*) FROM cache.issue WHERE project_id = '{NW}' AND gone = 0"),
        )
        .await;
        let in_groups: usize = data.groups.iter().map(|g| g.count).sum();
        assert_eq!(in_groups as i64, in_cache);
        assert_eq!(data.rows.len() as i64, in_cache);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn everything_by_project_lists_the_tracked_spaces_in_space_order() {
        let site = Site::new().await;
        let everything = site.everything().await;
        let view = site.first_view(everything).await;

        let data = site.data(everything, view, Narrowing::default()).await;

        assert_eq!(data.group_by, GroupBy::Project);
        assert_consistent(&data);
        let tree = site.tree().await;
        let keys: Vec<&str> = data.groups.iter().map(|g| g.key.as_str()).collect();
        assert_eq!(keys, PROJECT_IDS);
        let labels: Vec<&str> = data.groups.iter().map(|g| g.label.as_str()).collect();
        let names: Vec<&str> = tree.spaces.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(labels, names);
        assert!(
            data.groups
                .iter()
                .all(|g| matches!(g.mark, Some(GroupMark::Space { .. })))
        );
        assert!(data.groups.iter().all(|g| !g.collapsed_by_default));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn project_groups_carry_the_icon_the_owner_set_and_none_without_one() {
        let site = Site::new().await;
        let icon = |icon: Option<&str>| SpaceUpdate {
            icon: icon.map(str::to_string),
            ..SpaceUpdate::default()
        };
        space_update(site.db(), PROJECT_IDS[0].into(), icon(Some("rocket")))
            .await
            .unwrap();
        space_update(site.db(), PROJECT_IDS[1].into(), icon(Some("🚀")))
            .await
            .unwrap();
        space_update(site.db(), PROJECT_IDS[2].into(), icon(None))
            .await
            .unwrap();
        let everything = site.everything().await;
        let view = site.first_view(everything).await;
        view_set_group(site.db(), view, GroupBy::Project)
            .await
            .unwrap();

        let data = site.data(everything, view, Narrowing::default()).await;

        let tile = |key: &str| {
            let group = data.groups.iter().find(|g| g.key == key).unwrap();
            match group.mark.clone() {
                Some(GroupMark::Space { icon, initial, .. }) => {
                    (icon, initial, group.label.clone())
                }
                other => panic!("{key}: {other:?}"),
            }
        };
        for (key, expected) in [
            (PROJECT_IDS[0], Some("rocket")),
            (PROJECT_IDS[1], Some("🚀")),
            (PROJECT_IDS[2], None),
        ] {
            let (icon, initial, label) = tile(key);
            assert_eq!(icon.as_deref(), expected, "{key}");
            assert_eq!(
                initial,
                label.chars().next().unwrap().to_uppercase().to_string(),
                "{key}"
            );
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn every_grouping_splits_everything_and_puts_the_missing_value_group_last() {
        let site = Site::new().await;
        let everything = site.everything().await;
        let view = site.first_view(everything).await;

        for (by, none_key, required) in [
            (GroupBy::Due, "none", true),
            (GroupBy::Epic, "", true),
            (GroupBy::Release, "", true),
            (GroupBy::Assignee, "", false),
            (GroupBy::Priority, "", false),
            (GroupBy::Client, "", false),
            (GroupBy::Project, "", false),
            (GroupBy::Status, "", false),
            (GroupBy::None, "", false),
        ] {
            view_set_group(site.db(), view, by).await.unwrap();

            let data = site.data(everything, view, Narrowing::default()).await;

            assert_eq!(data.group_by, by, "{by:?}");
            assert!(!data.groups.is_empty(), "{by:?}");
            assert_consistent(&data);
            let position = data.groups.iter().position(|g| g.key == none_key);
            if by == GroupBy::None {
                assert_eq!(data.groups.len(), 1, "{by:?}");
            } else if let Some(position) = position {
                assert_eq!(position, data.groups.len() - 1, "{by:?}");
            } else {
                assert!(!required, "{by:?} has no group for a missing value");
            }
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn grouping_by_epic_marks_each_group_with_its_epic_color() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::Epic)
            .await
            .unwrap();

        let data = site.data(space, view, Narrowing::default()).await;

        let checkout = data
            .groups
            .iter()
            .find(|g| g.label == "Checkout")
            .expect("the Checkout epic group");
        assert_eq!(checkout.mark, Some(GroupMark::Epic { color: 1 }));
        assert_eq!(checkout.key, site.issue_id("NW-1020").await);
        assert!(group_keys(&data, checkout).contains(&"NW-1042".to_string()));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn grouping_by_assignee_puts_me_first() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::Assignee)
            .await
            .unwrap();

        let data = site.data(space, view, Narrowing::default()).await;

        assert_eq!(data.groups[0].key, ME_ACCOUNT_ID);
        assert_eq!(data.groups[0].label, "Alex Morgan");
    }
}

mod rows {
    use super::*;

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_row_shows_its_epic_assignee_release_and_priority_resolved() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        let row = row_of(&data, "NW-1042");
        assert_eq!(
            row.summary,
            "Checkout: address validation for DACH postcodes"
        );
        let epic = row.epic.as_ref().expect("an epic chip");
        assert_eq!(epic.name, "Checkout");
        assert_eq!(epic.id, site.issue_id("NW-1020").await);
        assert_eq!(epic.color, 1);
        assert_eq!(row.assignees.len(), 1);
        assert_eq!(row.assignees[0].account_id, ME_ACCOUNT_ID);
        assert_eq!(row.assignees[0].name, "Alex Morgan");
        assert_eq!(row.assignees[0].initials, "AM");
        assert_eq!(row.assignees[0].color, 1);
        assert_eq!(row.release.as_deref(), Some("2.4.0"));
        let priority = row.priority.as_ref().expect("a priority");
        assert_eq!((priority.name.as_str(), priority.level), ("High", 2));
        assert_eq!(row.due.as_deref(), Some("Oct 30"));
        assert_eq!(row.style, Style::Progress);
        assert_eq!(row.status_name, "In Progress");
    }

    async fn set_reporter(site: &Site, key: &str, reporter: Option<&str>) {
        let key = key.to_string();
        let reporter = reporter.map(str::to_string);
        site.db()
            .write(move |tx, _| {
                tx.execute(
                    "UPDATE cache.issue SET reporter_id = ?1 WHERE key = ?2",
                    rusqlite::params![reporter, key],
                )?;
                Ok(())
            })
            .await
            .unwrap();
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_row_shows_its_reporter_with_name_and_initials() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        let reporter = row_of(&data, "NW-1038")
            .reporter
            .as_ref()
            .expect("a reporter");
        assert_eq!(
            reporter.account_id,
            "712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e03"
        );
        assert_eq!(reporter.name, "Marta Klein");
        assert_eq!(reporter.initials, "MK");
        assert_ne!(reporter.color, 1);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn an_issue_without_a_reporter_has_none() {
        let site = Site::new().await;
        set_reporter(&site, "NW-1038", None).await;

        let data = site.nw_data(Narrowing::default()).await;

        assert_eq!(row_of(&data, "NW-1038").reporter, None);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_reporter_missing_from_the_user_cache_is_named_by_the_account_id() {
        let site = Site::new().await;
        set_reporter(&site, "NW-1038", Some("unknown-account")).await;

        let data = site.nw_data(Narrowing::default()).await;

        let reporter = row_of(&data, "NW-1038")
            .reporter
            .as_ref()
            .expect("a reporter");
        assert_eq!(reporter.account_id, "unknown-account");
        assert_eq!(reporter.name, "unknown-account");
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_highest_priority_is_level_one_and_epic_chips_use_the_five_tints() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        let highest = row_of(&data, "NW-1049").priority.clone().unwrap();
        assert_eq!((highest.name.as_str(), highest.level), ("Highest", 1));
        for row in data.rows.values() {
            if let Some(epic) = &row.epic {
                assert!((1..=5).contains(&epic.color), "{}", row.key);
            }
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_row_carries_the_updated_at_of_its_issue() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        let stored = query(
            site.db(),
            format!(
                "SELECT key, updated_at FROM cache.issue WHERE project_id = '{NW}' AND gone = 0"
            ),
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .await;
        assert!(!stored.is_empty());
        for (key, updated_at) in stored {
            if let Some(row) = data.rows.values().find(|row| row.key == key) {
                assert_eq!(row.updated_at, updated_at, "{key}");
                assert!(!row.updated_at.is_empty(), "{key}");
            }
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_row_shows_when_it_was_last_viewed_and_used_in_the_owners_zone() {
        let site = Site::new().await;
        for (key, at, viewed) in [
            ("NW-1042", "2026-10-28T09:05:00Z", true),
            ("NW-1044", "2026-10-27T15:00:00Z", false),
            ("NW-977", "2026-03-04T10:00:00Z", true),
        ] {
            let id = site.issue_id(key).await;
            let at = at.parse::<DateTime<Utc>>().unwrap();
            if viewed {
                issue_viewed(site.db(), id, at).await.unwrap();
            } else {
                issue_previewed(site.db(), id, at).await.unwrap();
            }
        }

        let data = site.nw_data(Narrowing::default()).await;

        let shown = |key: &str| {
            let row = row_of(&data, key);
            (row.last_view.as_deref(), row.last_interaction.as_deref())
        };
        assert_eq!(shown("NW-1042"), (Some("10:05"), Some("10:05")));
        assert_eq!(shown("NW-1044"), (None, Some("Yesterday")));
        assert_eq!(shown("NW-977"), (Some("Mar 4"), Some("Mar 4")));
        let touched = ["NW-1042", "NW-1044", "NW-977"];
        for row in data
            .rows
            .values()
            .filter(|r| !touched.contains(&r.key.as_str()))
        {
            assert_eq!(
                (&row.last_view, &row.last_interaction),
                (&None, &None),
                "{}",
                row.key
            );
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_last_view_and_interaction_of_a_row_serialize_in_camel_case() {
        let site = Site::new().await;
        let id = site.issue_id("NW-1042").await;
        issue_viewed(site.db(), id, "2026-10-28T09:05:00Z".parse().unwrap())
            .await
            .unwrap();

        let data = site.nw_data(Narrowing::default()).await;

        let json = serde_json::to_value(row_of(&data, "NW-1042")).unwrap();
        assert_eq!(json["lastView"], "10:05");
        assert_eq!(json["lastInteraction"], "10:05");
        let untouched = serde_json::to_value(row_of(&data, "NW-977")).unwrap();
        assert!(untouched["lastView"].is_null());
        assert!(untouched["lastInteraction"].is_null());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_of_another_list_is_not_found() {
        let site = Site::new().await;
        let (_, view) = site.nw().await;
        let everything = site.everything().await;

        let err = view_rows(site.db(), viewer(), everything, view, Narrowing::default())
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn an_unknown_view_is_not_found() {
        let site = Site::new().await;
        let (space, _) = site.nw().await;

        let err = view_rows(site.db(), viewer(), space, 99_999, Narrowing::default())
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }
}

mod sorting {
    use super::*;

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn by_key_ascending_orders_numerically_inside_each_group() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_sort(
            site.db(),
            view,
            Sort {
                by: SortBy::Key,
                descending: false,
            },
        )
        .await
        .unwrap();

        let data = site.data(space, view, Narrowing::default()).await;

        for group in &data.groups {
            let numbers: Vec<u64> = group_keys(&data, group)
                .iter()
                .map(|k| issue_number(k))
                .collect();
            assert!(
                numbers.windows(2).all(|w| w[0] < w[1]),
                "{}: {numbers:?}",
                group.label
            );
        }
        let done = data.groups.iter().find(|g| g.label == "Done").unwrap();
        assert_eq!(group_keys(&data, done)[0], "NW-977");
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn by_updated_descending_puts_the_latest_change_first_inside_each_group() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_sort(
            site.db(),
            view,
            Sort {
                by: SortBy::Updated,
                descending: true,
            },
        )
        .await
        .unwrap();
        let updated: HashMap<String, String> =
            query(site.db(), "SELECT id, updated_at FROM cache.issue", |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .await
            .into_iter()
            .collect();

        let data = site.data(space, view, Narrowing::default()).await;

        for group in &data.groups {
            let stamps: Vec<&String> = group.row_ids.iter().map(|id| &updated[id]).collect();
            assert!(stamps.windows(2).all(|w| w[0] >= w[1]), "{}", group.label);
        }
    }

    async fn ungrouped_keys_sorted_by(
        site: &Site,
        by: SortBy,
        descending: bool,
        stamps: &[(&str, &str)],
    ) -> Vec<String> {
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::None)
            .await
            .unwrap();
        view_set_sort(site.db(), view, Sort { by, descending })
            .await
            .unwrap();
        for (key, at) in stamps {
            let id = site.issue_id(key).await;
            issue_viewed(site.db(), id, at.parse().unwrap())
                .await
                .unwrap();
        }
        let data = site.data(space, view, Narrowing::default()).await;
        assert_eq!(data.groups.len(), 1);
        group_keys(&data, &data.groups[0])
    }

    const VIEWED: [(&str, &str); 3] = [
        ("NW-1042", "2026-10-28T09:00:00Z"),
        ("NW-1044", "2026-10-27T09:00:00Z"),
        ("NW-977", "2026-10-20T09:00:00Z"),
    ];

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn by_last_view_ascending_lists_the_oldest_view_first_and_never_viewed_issues_last() {
        let site = Site::new().await;

        let keys = ungrouped_keys_sorted_by(&site, SortBy::LastView, false, &VIEWED).await;

        assert_eq!(keys[..3], ["NW-977", "NW-1044", "NW-1042"]);
        assert_eq!(
            keys.len(),
            site.nw_data(Narrowing::default()).await.rows.len()
        );
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn by_last_view_descending_lists_the_latest_view_first_and_never_viewed_issues_last() {
        let site = Site::new().await;

        let keys = ungrouped_keys_sorted_by(&site, SortBy::LastView, true, &VIEWED).await;

        assert_eq!(keys[..3], ["NW-1042", "NW-1044", "NW-977"]);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn by_last_interaction_orders_by_the_interaction_and_puts_untouched_issues_last() {
        let site = Site::new().await;
        let (_, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::None)
            .await
            .unwrap();
        view_set_sort(
            site.db(),
            view,
            Sort {
                by: SortBy::LastInteraction,
                descending: true,
            },
        )
        .await
        .unwrap();
        for (key, at, viewed) in [
            ("NW-1042", "2026-10-26T09:00:00Z", true),
            ("NW-1044", "2026-10-28T09:00:00Z", false),
            ("NW-977", "2026-10-27T09:00:00Z", false),
        ] {
            let id = site.issue_id(key).await;
            let at = at.parse::<DateTime<Utc>>().unwrap();
            if viewed {
                issue_viewed(site.db(), id, at).await.unwrap();
            } else {
                issue_previewed(site.db(), id, at).await.unwrap();
            }
        }

        let (space, view) = site.nw().await;
        let data = site.data(space, view, Narrowing::default()).await;

        assert_eq!(
            group_keys(&data, &data.groups[0])[..3],
            ["NW-1044", "NW-977", "NW-1042"]
        );
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn two_calls_return_the_same_order() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_sort(
            site.db(),
            view,
            Sort {
                by: SortBy::Priority,
                descending: false,
            },
        )
        .await
        .unwrap();

        let first = site.data(space, view, Narrowing::default()).await;
        let second = site.data(space, view, Narrowing::default()).await;

        assert_eq!(first, second);
    }
}

mod narrowing {
    use super::*;

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn me_keeps_only_the_issues_assigned_to_me() {
        let site = Site::new().await;

        let data = site
            .nw_data(Narrowing {
                me: true,
                ..Narrowing::default()
            })
            .await;

        let mine = number(
            site.db(),
            format!(
                "SELECT COUNT(*) FROM cache.issue
                 WHERE project_id = '{NW}' AND gone = 0 AND assignee_id = '{ME_ACCOUNT_ID}'"
            ),
        )
        .await;
        assert!(mine > 0);
        assert_eq!(data.rows.len() as i64, mine);
        assert_consistent(&data);
        assert!(
            data.rows
                .values()
                .all(|row| row.assignees.first().map(|p| p.account_id.as_str())
                    == Some(ME_ACCOUNT_ID))
        );
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_person_keeps_only_the_issues_assigned_to_them() {
        let site = Site::new().await;

        let data = site.nw_data(narrowing_person(JONAS_ACCOUNT_ID)).await;

        let expected = strings(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '{NW}' AND gone = 0 AND assignee_id = '{JONAS_ACCOUNT_ID}'
                 ORDER BY key"
            ),
        )
        .await;
        assert!(!expected.is_empty());
        assert_eq!(sorted_keys(&data), expected);
        assert!(
            data.rows
                .values()
                .all(|row| is_assigned_to(row, JONAS_ACCOUNT_ID))
        );
        assert_consistent(&data);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn without_a_person_nobody_is_left_out() {
        let site = Site::new().await;

        let everyone = site.nw_data(Narrowing::default()).await;
        let nobody_named = site
            .nw_data(Narrowing {
                person: None,
                ..Narrowing::default()
            })
            .await;

        assert_eq!(nobody_named, everyone);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_person_and_text_both_have_to_match() {
        let site = Site::new().await;

        let data = site
            .nw_data(Narrowing {
                person: Some(JONAS_ACCOUNT_ID.into()),
                text: "nw-10".into(),
                ..Narrowing::default()
            })
            .await;

        let expected = strings(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '{NW}' AND gone = 0 AND assignee_id = '{JONAS_ACCOUNT_ID}'
                   AND key LIKE '%NW-10%' ORDER BY key"
            ),
        )
        .await;
        assert!(!expected.is_empty());
        assert_eq!(sorted_keys(&data), expected);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_person_in_list_mode_tests_every_row_on_its_own() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        let hidden = site
            .data(space, view, narrowing_person(JONAS_ACCOUNT_ID))
            .await;
        view_set_subtasks(site.db(), view, SubtaskMode::List)
            .await
            .unwrap();

        let data = site
            .data(space, view, narrowing_person(JONAS_ACCOUNT_ID))
            .await;

        assert!(
            data.rows
                .values()
                .all(|row| is_assigned_to(row, JONAS_ACCOUNT_ID))
        );
        let keys = sorted_keys(&data);
        for key in sorted_keys(&hidden) {
            assert!(keys.contains(&key), "{key}");
        }
        assert_consistent(&data);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_person_in_hierarchy_mode_narrows_the_roots_only() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_subtasks(site.db(), view, SubtaskMode::Hierarchy)
            .await
            .unwrap();

        let data = site
            .data(space, view, narrowing_person(JONAS_ACCOUNT_ID))
            .await;

        let top: Vec<&Row> = data
            .rows
            .values()
            .filter(|row| {
                row.parent_id
                    .as_ref()
                    .is_none_or(|parent| !data.rows.contains_key(parent))
            })
            .collect();
        assert!(!top.is_empty());
        for row in top {
            assert!(is_assigned_to(row, JONAS_ACCOUNT_ID), "{}", row.key);
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn text_ignores_case_and_accents() {
        let site = Site::new().await;
        site.db()
            .write(|tx, _| {
                tx.execute(
                    "UPDATE cache.issue SET summary = 'Neue Säule im Footer' WHERE key = 'NW-1042'",
                    [],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        for needle in ["saule", "SAULE", "säule", "SÄULE", "  Säule "] {
            let data = site.nw_data(narrowing_text(needle)).await;

            assert_eq!(sorted_keys(&data), ["NW-1042"], "{needle}");
            assert_consistent(&data);
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn text_also_matches_the_key() {
        let site = Site::new().await;

        let data = site.nw_data(narrowing_text("nw-104")).await;

        let expected = strings(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '{NW}' AND gone = 0
                   AND key LIKE '%NW-104%' ORDER BY key"
            ),
        )
        .await;
        assert!(expected.len() > 1);
        assert_eq!(sorted_keys(&data), expected);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn text_that_matches_nothing_gives_no_groups() {
        let site = Site::new().await;

        let data = site.nw_data(narrowing_text("zzzz-no-such-text")).await;

        assert!(data.groups.is_empty());
        assert!(data.rows.is_empty());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn an_epic_keeps_only_its_children() {
        let site = Site::new().await;
        let epic = site.issue_id("NW-1020").await;

        let data = site
            .nw_data(Narrowing {
                epic: Some(epic.clone()),
                ..Narrowing::default()
            })
            .await;

        let children = strings(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '{NW}' AND gone = 0 AND parent_id = '{epic}' ORDER BY key"
            ),
        )
        .await;
        assert!(!children.is_empty());
        assert_eq!(sorted_keys(&data), children);
        assert!(
            data.rows
                .values()
                .all(|row| row.epic.as_ref().map(|e| e.id.as_str()) == Some(epic.as_str()))
        );
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_narrowings_combine() {
        let site = Site::new().await;
        let epic = site.issue_id("NW-1020").await;

        let data = site
            .nw_data(Narrowing {
                me: true,
                text: "checkout".into(),
                epic: Some(epic),
                ..Narrowing::default()
            })
            .await;

        assert!(!data.rows.is_empty());
        for row in data.rows.values() {
            assert_eq!(row.assignees[0].account_id, ME_ACCOUNT_ID, "{}", row.key);
            assert_eq!(row.epic.as_ref().unwrap().name, "Checkout", "{}", row.key);
        }
    }
}

mod custom_columns {
    use super::*;

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_user_field_is_a_person_cell_and_a_number_field_is_text() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        opt_in(site.db(), &[REVIEWER, STORY_POINTS]).await;
        view_set_columns(
            site.db(),
            view,
            vec!["assignee".into(), REVIEWER.into(), STORY_POINTS.into()],
        )
        .await
        .unwrap();
        site.sync().await;
        let reviewer = query(
            site.db(),
            format!(
                "SELECT json_extract(custom, '$.\"{REVIEWER}\".accountId')
                 FROM cache.issue WHERE key = 'NW-1042'"
            ),
            |row| row.get::<_, Option<String>>(0),
        )
        .await
        .remove(0)
        .expect("the sync fetched the reviewer field");

        let data = site.data(space, view, Narrowing::default()).await;

        assert_eq!(data.columns, ["assignee", REVIEWER, STORY_POINTS]);
        let row = row_of(&data, "NW-1042");
        match &row.custom[REVIEWER] {
            Cell::Person(person) => assert_eq!(person.account_id, reviewer),
            other => panic!("expected a person, got {other:?}"),
        }
        match &row.custom[STORY_POINTS] {
            Cell::Text(points) => assert_eq!(points.parse::<f64>().unwrap(), 5.0, "{points}"),
            other => panic!("expected text, got {other:?}"),
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_field_without_a_value_has_no_cell() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        opt_in(site.db(), &[REVIEWER, STORY_POINTS]).await;
        view_set_columns(site.db(), view, vec![REVIEWER.into(), STORY_POINTS.into()])
            .await
            .unwrap();
        site.sync().await;

        let data = site.data(space, view, Narrowing::default()).await;

        let row = row_of(&data, "NW-1049");
        assert!(!row.custom.contains_key(REVIEWER));
        assert!(row.custom.contains_key(STORY_POINTS));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_custom_column_the_owner_has_not_opted_in_is_dropped_from_the_view() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_columns(site.db(), view, vec!["assignee".into(), REVIEWER.into()])
            .await
            .unwrap();
        site.sync().await;

        let data = site.data(space, view, Narrowing::default()).await;

        assert_eq!(data.columns, ["assignee"]);
        assert!(data.rows.values().all(|row| row.custom.is_empty()));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn custom_cells_appear_only_for_the_columns_the_view_shows() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        assert!(data.rows.values().all(|row| row.custom.is_empty()));
    }
}

mod status_styles {
    use super::*;

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_chosen_style_moves_the_status_into_that_group_and_automatic_restores_it() {
        let site = Site::new().await;
        let status = text(
            site.db(),
            "SELECT status_id FROM cache.issue WHERE key = 'NW-1038'",
        )
        .await;
        let group_of = |data: &ViewData| -> Group {
            data.groups
                .iter()
                .find(|g| g.key == status)
                .expect("the status group")
                .clone()
        };
        let before = group_of(&site.nw_data(Narrowing::default()).await);
        assert_eq!(style_of(&before), Some(Style::Review));

        let rows = status_style_set(site.db(), NW.into(), status.clone(), Some(Style::Blocked))
            .await
            .unwrap();
        let chosen = site.nw_data(Narrowing::default()).await;

        let row = rows.iter().find(|r| r.id == status).unwrap();
        assert_eq!(row.chosen, Some(Style::Blocked));
        assert_eq!(row.detected, Style::Review);
        let moved = group_of(&chosen);
        assert_eq!(
            moved.mark,
            Some(GroupMark::Status {
                style: Style::Blocked
            })
        );
        assert_eq!(moved.row_ids, before.row_ids);
        assert_eq!(row_of(&chosen, "NW-1038").style, Style::Blocked);
        let listed = status_styles_list(site.db(), NW.into()).await.unwrap();
        assert_eq!(
            listed.iter().find(|r| r.id == status).unwrap().chosen,
            Some(Style::Blocked)
        );
        assert_eq!(listed.iter().filter(|r| r.chosen.is_some()).count(), 1);

        status_style_set(site.db(), NW.into(), status.clone(), None)
            .await
            .unwrap();
        let restored = group_of(&site.nw_data(Narrowing::default()).await);

        assert_eq!(restored, before);
        let listed = status_styles_list(site.db(), NW.into()).await.unwrap();
        assert!(listed.iter().all(|r| r.chosen.is_none()));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_style_chosen_in_one_space_leaves_the_same_status_in_another_space_detected() {
        let site = Site::new().await;
        let shared = text(
            site.db(),
            format!(
                "SELECT a.status_id FROM cache.issue a JOIN cache.issue b ON b.status_id = a.status_id
                 WHERE a.project_id = '{NW}' AND b.project_id = '10002' AND a.gone = 0 AND b.gone = 0
                 ORDER BY a.status_id LIMIT 1"
            ),
        )
        .await;
        let in_nw = text(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '{NW}' AND status_id = '{shared}' AND gone = 0 ORDER BY key LIMIT 1"
            ),
        )
        .await;
        let in_other = text(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '10002' AND status_id = '{shared}' AND gone = 0 ORDER BY key LIMIT 1"
            ),
        )
        .await;
        let other_space = number(
            site.db(),
            "SELECT id FROM filter_list WHERE kind = 'space' AND project_id = '10002'",
        )
        .await;
        let other_view = site.first_view(other_space).await;
        let detected = row_of(
            &site
                .data(other_space, other_view, Narrowing::default())
                .await,
            &in_other,
        )
        .style;

        status_style_set(site.db(), NW.into(), shared.clone(), Some(Style::Blocked))
            .await
            .unwrap();

        let nw = site.nw_data(Narrowing::default()).await;
        let other = site
            .data(other_space, other_view, Narrowing::default())
            .await;
        assert_eq!(row_of(&nw, &in_nw).style, Style::Blocked);
        assert_eq!(row_of(&other, &in_other).style, detected);
        let listed = status_styles_list(site.db(), "10002".into()).await.unwrap();
        assert!(listed.iter().all(|r| r.chosen.is_none()));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn styling_an_unknown_status_is_not_found() {
        let site = Site::new().await;

        let err = status_style_set(site.db(), NW.into(), "99999".into(), Some(Style::Done))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }
}

mod board {
    use super::*;

    impl Site {
        async fn board(&self, list: i64, view: i64, narrowing: Narrowing) -> BoardData {
            view_board(self.db(), viewer(), list, view, narrowing)
                .await
                .unwrap()
        }

        async fn nw_board(&self, narrowing: Narrowing) -> BoardData {
            let (space, view) = self.nw().await;
            self.board(space, view, narrowing).await
        }
    }

    fn rank(style: Style) -> u8 {
        match style {
            Style::Backlog => 0,
            Style::Todo => 1,
            Style::Progress => 2,
            Style::Blocked => 3,
            Style::Review => 4,
            Style::Done => 5,
        }
    }

    fn column<'a>(board: &'a BoardData, status_id: &str) -> &'a BoardColumn {
        board
            .columns
            .iter()
            .find(|c| c.key == status_id)
            .unwrap_or_else(|| panic!("no column {status_id}"))
    }

    fn shown(board: &BoardData) -> usize {
        board.columns.iter().map(|c| c.ids.len()).sum()
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn columns_follow_the_style_order_of_the_board() {
        let site = Site::new().await;

        let board = site.nw_board(Narrowing::default()).await;

        let mut styles: Vec<Style> = board.columns.iter().map(|c| c.style).collect();
        styles.dedup();
        assert_eq!(
            styles,
            [
                Style::Todo,
                Style::Progress,
                Style::Blocked,
                Style::Review,
                Style::Done
            ]
        );
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn columns_of_one_style_follow_the_cached_status_order() {
        let site = Site::new().await;
        let positions: HashMap<String, i64> =
            query(site.db(), "SELECT id, rowid FROM cache.status", |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .await
            .into_iter()
            .collect();

        let board = site.everything_board().await;

        let keys: Vec<(u8, i64)> = board
            .columns
            .iter()
            .map(|c| (rank(c.style), positions[&c.key]))
            .collect();
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "{keys:?}");
        let ids: std::collections::HashSet<&str> =
            board.columns.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(ids.len(), board.columns.len());
    }

    impl Site {
        async fn everything_board(&self) -> BoardData {
            let everything = self.everything().await;
            let view = self.first_view(everything).await;
            view_set_group(self.db(), view, GroupBy::Status)
                .await
                .unwrap();
            self.board(everything, view, Narrowing::default()).await
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn each_column_holds_the_lists_rows_of_its_status_in_the_view_sort() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_sort(
            site.db(),
            view,
            Sort {
                by: SortBy::Key,
                descending: false,
            },
        )
        .await
        .unwrap();

        let board = site.board(space, view, Narrowing::default()).await;
        let list = site.data(space, view, Narrowing::default()).await;

        assert_eq!(board.columns.len(), list.groups.len());
        for group in &list.groups {
            let column = column(&board, &group.key);
            assert_eq!(column.ids, group.row_ids, "{}", group.label);
            assert_eq!(column.name, group.label);
        }
        assert_eq!(board.rows, list.rows);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_column_counts_add_up_to_the_rows() {
        let site = Site::new().await;

        let board = site.nw_board(Narrowing::default()).await;

        let in_cache = number(
            site.db(),
            format!("SELECT COUNT(*) FROM cache.issue WHERE project_id = '{NW}' AND gone = 0"),
        )
        .await;
        assert_eq!(shown(&board) as i64, in_cache);
        assert_eq!(board.rows.len() as i64, in_cache);
        for column in &board.columns {
            assert!(!column.ids.is_empty(), "{}", column.name);
            assert!(column.ids.iter().all(|id| board.rows.contains_key(id)));
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn me_and_text_narrow_the_cards() {
        let site = Site::new().await;

        let mine = site
            .nw_board(Narrowing {
                me: true,
                ..Narrowing::default()
            })
            .await;
        let found = site.nw_board(narrowing_text("nw-104")).await;

        assert!(!mine.rows.is_empty());
        assert_eq!(shown(&mine), mine.rows.len());
        assert!(
            mine.rows
                .values()
                .all(|row| row.assignees.first().map(|p| p.account_id.as_str())
                    == Some(ME_ACCOUNT_ID))
        );
        let expected = strings(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '{NW}' AND gone = 0
                   AND key LIKE '%NW-104%' ORDER BY key"
            ),
        )
        .await;
        let mut keys: Vec<String> = found.rows.values().map(|r| r.key.clone()).collect();
        keys.sort();
        assert_eq!(keys, expected);
        assert_eq!(shown(&found), expected.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_person_narrows_the_cards_to_their_issues() {
        let site = Site::new().await;

        let board = site.nw_board(narrowing_person(JONAS_ACCOUNT_ID)).await;

        let expected = strings(
            site.db(),
            format!(
                "SELECT key FROM cache.issue
                 WHERE project_id = '{NW}' AND gone = 0 AND assignee_id = '{JONAS_ACCOUNT_ID}'
                 ORDER BY key"
            ),
        )
        .await;
        assert!(!expected.is_empty());
        let mut keys: Vec<String> = board.rows.values().map(|r| r.key.clone()).collect();
        keys.sort();
        assert_eq!(keys, expected);
        assert_eq!(shown(&board), expected.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn text_that_matches_nothing_gives_no_columns() {
        let site = Site::new().await;

        let board = site.nw_board(narrowing_text("zzzz-no-such-text")).await;

        assert!(board.columns.is_empty());
        assert!(board.rows.is_empty());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn only_done_columns_start_collapsed() {
        let site = Site::new().await;

        let board = site.nw_board(Narrowing::default()).await;

        assert!(board.columns.iter().any(|c| c.style == Style::Done));
        for column in &board.columns {
            assert_eq!(
                column.collapsed,
                column.style == Style::Done,
                "{}",
                column.name
            );
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn collapsing_and_expanding_a_column_persists_across_reads() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        let before = site.board(space, view, Narrowing::default()).await;
        let open = before.columns.iter().find(|c| !c.collapsed).unwrap();
        let done = before
            .columns
            .iter()
            .find(|c| c.style == Style::Done)
            .unwrap();

        view_set_column_collapsed(site.db(), view, open.key.clone(), true)
            .await
            .unwrap();
        view_set_column_collapsed(site.db(), view, done.key.clone(), false)
            .await
            .unwrap();

        for _ in 0..2 {
            let after = site.board(space, view, Narrowing::default()).await;
            for c in &after.columns {
                let expected = match &c.key {
                    id if *id == open.key => true,
                    id if *id == done.key => false,
                    _ => c.style == Style::Done,
                };
                assert_eq!(c.collapsed, expected, "{}", c.name);
            }
            assert_eq!(
                after.columns.iter().map(|c| &c.ids).collect::<Vec<_>>(),
                before.columns.iter().map(|c| &c.ids).collect::<Vec<_>>()
            );
        }
        view_set_column_collapsed(site.db(), view, open.key.clone(), false)
            .await
            .unwrap();
        let reopened = site.board(space, view, Narrowing::default()).await;
        assert!(!column(&reopened, &open.key).collapsed);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn an_override_for_a_status_that_is_not_shown_changes_nothing() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        let before = site.board(space, view, Narrowing::default()).await;

        view_set_column_collapsed(site.db(), view, "99999".into(), true)
            .await
            .unwrap();

        assert_eq!(site.board(space, view, Narrowing::default()).await, before);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_collapsed_override_survives_narrowing_away_its_column() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        let all = site.board(space, view, Narrowing::default()).await;
        let status = all.columns[0].key.clone();
        view_set_column_collapsed(site.db(), view, status.clone(), true)
            .await
            .unwrap();

        let none = site
            .board(space, view, narrowing_text("zzzz-no-such-text"))
            .await;
        let back = site.board(space, view, Narrowing::default()).await;

        assert!(none.columns.is_empty());
        assert!(column(&back, &status).collapsed);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn card_fields_follow_the_views_columns() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        opt_in(site.db(), &[REVIEWER]).await;

        let default = site.board(space, view, Narrowing::default()).await;
        let list_columns = site.data(space, view, Narrowing::default()).await.columns;
        view_set_columns(site.db(), view, vec!["priority".into(), REVIEWER.into()])
            .await
            .unwrap();
        let changed = site.board(space, view, Narrowing::default()).await;

        assert_eq!(default.card_fields, list_columns);
        assert_eq!(changed.card_fields, ["priority", REVIEWER]);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_of_another_list_is_not_found() {
        let site = Site::new().await;
        let (_, view) = site.nw().await;
        let everything = site.everything().await;

        let err = view_board(site.db(), viewer(), everything, view, Narrowing::default())
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_board_serializes_for_the_page_in_camel_case() {
        let site = Site::new().await;

        let board = site.nw_board(narrowing_text("nw-1049")).await;

        let value = serde_json::to_value(&board).unwrap();
        assert_eq!(value["cardFields"], serde_json::json!(board.card_fields));
        let first = &value["columns"][0];
        assert_eq!(first["key"], board.columns[0].key.as_str());
        assert_eq!(first["name"], board.columns[0].name.as_str());
        assert_eq!(first["collapsed"], board.columns[0].collapsed);
        assert_eq!(first["ids"], serde_json::json!(board.columns[0].ids));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn grouping_by_assignee_gives_one_column_per_person_and_one_for_unassigned() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::Assignee)
            .await
            .unwrap();

        let board = site.board(space, view, Narrowing::default()).await;
        let list = site.data(space, view, Narrowing::default()).await;

        assert_eq!(board.columns.len(), list.groups.len());
        for (column, group) in board.columns.iter().zip(&list.groups) {
            assert_eq!(column.key, group.key);
            assert_eq!(column.name, group.label);
            assert_eq!(column.mark, group.mark);
            assert_eq!(column.ids, group.row_ids);
            assert_eq!(column.style, Style::Todo);
        }
        assert_eq!(board.columns[0].key, ME_ACCOUNT_ID);
        assert!(matches!(
            board.columns[0].mark,
            Some(GroupMark::Person { .. })
        ));
        assert_eq!(shown(&board), board.rows.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn grouping_by_status_type_gives_one_column_per_style_in_the_board_order() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::StatusType)
            .await
            .unwrap();

        let board = site.board(space, view, Narrowing::default()).await;

        let styles: Vec<Style> = board.columns.iter().map(|c| c.style).collect();
        let mut ordered = styles.clone();
        ordered.sort_by_key(|style| rank(*style));
        ordered.dedup();
        assert_eq!(styles, ordered);
        for column in &board.columns {
            assert_eq!(column.name, column.style.name());
            assert_eq!(
                column.mark,
                Some(GroupMark::Status {
                    style: column.style
                })
            );
            assert_eq!(
                serde_json::to_value(column.style).unwrap(),
                serde_json::json!(column.key)
            );
            assert_eq!(column.collapsed, column.style == Style::Done);
            for id in &column.ids {
                assert_eq!(board.rows[id].style, column.style);
            }
        }
        assert_eq!(shown(&board), board.rows.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_list_grouped_by_status_type_has_one_group_per_style_in_the_list_order() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::StatusType)
            .await
            .unwrap();

        let data = site.data(space, view, Narrowing::default()).await;

        let styles: Vec<Style> = data
            .groups
            .iter()
            .map(|g| style_of(g).expect("a status mark"))
            .collect();
        let mut ordered = styles.clone();
        ordered.sort();
        ordered.dedup();
        assert_eq!(styles, ordered);
        for group in &data.groups {
            let style = style_of(group).unwrap();
            assert_eq!(group.label, style.name());
            assert_eq!(group.collapsed_by_default, style == Style::Done);
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn grouping_by_priority_gives_one_column_per_level() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::Priority)
            .await
            .unwrap();

        let board = site.board(space, view, Narrowing::default()).await;

        let levels: Vec<u8> = board
            .columns
            .iter()
            .filter_map(|c| match c.mark {
                Some(GroupMark::Priority { level }) => Some(level),
                _ => None,
            })
            .collect();
        assert!(levels.len() > 1);
        assert!(levels.windows(2).all(|w| w[0] < w[1]), "{levels:?}");
        assert_eq!(column(&board, "Highest").name, "Highest");
        assert!(board.columns.iter().all(|c| c.style == Style::Todo));
        assert_eq!(shown(&board), board.rows.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn collapsing_a_group_column_persists_by_the_groups_key() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_group(site.db(), view, GroupBy::Assignee)
            .await
            .unwrap();
        let before = site.board(space, view, Narrowing::default()).await;
        assert!(before.columns.iter().all(|c| !c.collapsed));

        view_set_column_collapsed(site.db(), view, ME_ACCOUNT_ID.into(), true)
            .await
            .unwrap();

        for _ in 0..2 {
            let after = site.board(space, view, Narrowing::default()).await;
            for c in &after.columns {
                assert_eq!(c.collapsed, c.key == ME_ACCOUNT_ID, "{}", c.name);
            }
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn an_ungrouped_view_still_shows_status_columns() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        let by_status = site.board(space, view, Narrowing::default()).await;
        view_set_group(site.db(), view, GroupBy::None)
            .await
            .unwrap();

        let ungrouped = site.board(space, view, Narrowing::default()).await;

        assert_eq!(ungrouped, by_status);
    }
}

mod view_filters {
    use super::*;

    fn bugs() -> Filter {
        Filter {
            conditions: vec![Condition::is(Field::Type, "Bug")],
        }
    }

    /// The Website relaunch Space's first two views.
    async fn two_views(site: &Site) -> (i64, i64, i64) {
        let space = site.nw_space().await;
        let views = views_of(site.db(), space).await.unwrap();
        (space, views[0].id, views[1].id)
    }

    async fn set_bugs(site: &Site, view: i64) {
        view_set_filter(site.db(), viewer(), view, bugs())
            .await
            .unwrap();
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_filter_narrows_only_its_own_view() {
        let site = Site::new().await;
        let (space, filtered, other) = two_views(&site).await;
        let whole = site.data(space, other, Narrowing::default()).await;

        set_bugs(&site, filtered).await;

        let narrowed = site.data(space, filtered, Narrowing::default()).await;
        let untouched = site.data(space, other, Narrowing::default()).await;
        assert_eq!(sorted_keys(&untouched), sorted_keys(&whole));
        let keys = sorted_keys(&narrowed);
        assert!(!keys.is_empty());
        assert!(keys.len() < whole.rows.len());
        for key in &keys {
            assert_eq!(
                text(
                    site.db(),
                    format!("SELECT issue_type FROM cache.issue WHERE key = '{key}'")
                )
                .await,
                "Bug",
                "{key}"
            );
        }
        assert_consistent(&narrowed);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_filter_narrows_the_board_of_that_view() {
        let site = Site::new().await;
        let (space, filtered, other) = two_views(&site).await;
        let board = |view: i64| view_board(site.db(), viewer(), space, view, Narrowing::default());
        let whole = board(other).await.unwrap();

        set_bugs(&site, filtered).await;

        let narrowed = board(filtered).await.unwrap();
        let untouched = board(other).await.unwrap();
        assert_eq!(untouched.rows.len(), whole.rows.len());
        assert!(!narrowed.rows.is_empty());
        assert!(narrowed.rows.len() < whole.rows.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_sidebar_counts_ignore_view_filters() {
        let site = Site::new().await;
        let (_, filtered, _) = two_views(&site).await;
        let before = site.tree().await;

        set_bugs(&site, filtered).await;

        assert_eq!(site.tree().await, before);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_broken_view_filter_fails_only_that_view() {
        let site = Site::new().await;
        let (space, broken, other) = two_views(&site).await;
        site.db()
            .write(move |tx, _| {
                tx.execute(
                    "UPDATE view SET filter = 'not json' WHERE id = ?1",
                    [broken],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let failed = view_rows(site.db(), viewer(), space, broken, Narrowing::default())
            .await
            .unwrap_err();
        let board = view_board(site.db(), viewer(), space, broken, Narrowing::default())
            .await
            .unwrap_err();
        let working = site.data(space, other, Narrowing::default()).await;

        assert_eq!(failed.kind(), ErrorKind::InvalidInput);
        assert_eq!(board.kind(), ErrorKind::InvalidInput);
        assert!(!working.rows.is_empty());
    }
}

mod drafts {
    use super::*;

    fn bugs() -> Vec<Condition> {
        vec![Condition::is(Field::Type, "Bug")]
    }

    fn view_draft(conditions: Vec<Condition>) -> Narrowing {
        Narrowing {
            view_draft: Some(conditions),
            ..Narrowing::default()
        }
    }

    fn list_draft(conditions: Vec<Condition>) -> Narrowing {
        Narrowing {
            list_draft: Some(conditions),
            ..Narrowing::default()
        }
    }

    /// The Website relaunch Space's first two views.
    async fn two_views(site: &Site) -> (i64, i64, i64) {
        let space = site.nw_space().await;
        let views = views_of(site.db(), space).await.unwrap();
        (space, views[0].id, views[1].id)
    }

    async fn stored_filter(site: &Site, list: i64, view: i64) -> Option<String> {
        views_of(site.db(), list)
            .await
            .unwrap()
            .into_iter()
            .find(|v| v.id == view)
            .unwrap()
            .filter
    }

    async fn bug_hunt(site: &Site) -> (i64, i64) {
        let space = site.nw_space().await;
        let list = list_create(
            site.db(),
            viewer(),
            space,
            "Bug hunt".into(),
            Some(Filter { conditions: bugs() }),
        )
        .await
        .unwrap();
        (list, site.first_view(list).await)
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_draft_replaces_the_stored_view_conditions_without_writing_them() {
        let site = Site::new().await;
        let (space, filtered, other) = two_views(&site).await;
        let whole = site.data(space, other, Narrowing::default()).await;
        view_set_filter(site.db(), viewer(), filtered, Filter { conditions: bugs() })
            .await
            .unwrap();
        let stored = stored_filter(&site, space, filtered).await;
        let narrowed = site.data(space, filtered, Narrowing::default()).await;

        let cleared = site.data(space, filtered, view_draft(Vec::new())).await;

        assert!(narrowed.rows.len() < whole.rows.len());
        assert_eq!(sorted_keys(&cleared), sorted_keys(&whole));
        assert_eq!(stored_filter(&site, space, filtered).await, stored);
        let again = site.data(space, filtered, Narrowing::default()).await;
        assert_eq!(sorted_keys(&again), sorted_keys(&narrowed));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_draft_narrows_a_view_that_has_no_conditions_the_way_saving_them_would() {
        let site = Site::new().await;
        let (space, draft_view, saved_view) = two_views(&site).await;

        let drafted = site.data(space, draft_view, view_draft(bugs())).await;

        assert_eq!(stored_filter(&site, space, draft_view).await, None);
        view_set_filter(
            site.db(),
            viewer(),
            saved_view,
            Filter { conditions: bugs() },
        )
        .await
        .unwrap();
        let saved = site.data(space, saved_view, Narrowing::default()).await;
        assert!(!drafted.rows.is_empty());
        assert_eq!(sorted_keys(&drafted), sorted_keys(&saved));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_draft_also_replaces_the_conditions_of_the_board() {
        let site = Site::new().await;
        let (space, filtered, other) = two_views(&site).await;
        let board = |view: i64, narrowing: Narrowing| {
            view_board(site.db(), viewer(), space, view, narrowing)
        };
        let whole = board(other, Narrowing::default()).await.unwrap();
        view_set_filter(site.db(), viewer(), filtered, Filter { conditions: bugs() })
            .await
            .unwrap();
        let stored = stored_filter(&site, space, filtered).await;

        let cleared = board(filtered, view_draft(Vec::new())).await.unwrap();
        let bug_cards = board(other, view_draft(bugs())).await.unwrap();

        assert_eq!(cleared.rows.len(), whole.rows.len());
        assert!(!bug_cards.rows.is_empty());
        assert!(bug_cards.rows.len() < whole.rows.len());
        assert_eq!(stored_filter(&site, space, filtered).await, stored);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_list_draft_replaces_the_filter_lists_own_conditions_without_writing_them() {
        let site = Site::new().await;
        let (space, space_view) = site.nw().await;
        let whole = site.data(space, space_view, Narrowing::default()).await;
        let (list, view) = bug_hunt(&site).await;
        let saved = site.data(list, view, Narrowing::default()).await;

        let cleared = site.data(list, view, list_draft(Vec::new())).await;
        let board = view_board(site.db(), viewer(), list, view, list_draft(Vec::new()))
            .await
            .unwrap();

        assert!(saved.rows.len() < whole.rows.len());
        assert_eq!(sorted_keys(&cleared), sorted_keys(&whole));
        assert_eq!(board.rows.len(), whole.rows.len());
        let stored = list_conditions(site.db(), list, None).await.unwrap();
        assert_eq!(stored.own, bugs());
        let again = site.data(list, view, Narrowing::default()).await;
        assert_eq!(sorted_keys(&again), sorted_keys(&saved));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_list_draft_on_a_space_is_ignored() {
        let site = Site::new().await;
        let whole = site.nw_data(Narrowing::default()).await;

        let drafted = site.nw_data(list_draft(bugs())).await;

        assert_eq!(sorted_keys(&drafted), sorted_keys(&whole));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_draft_that_does_not_compile_fails_the_rows() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        let unknown = vec![Condition::is(
            Field::Custom("customfield_99999".into()),
            "x",
        )];

        let err = view_rows(site.db(), viewer(), space, view, view_draft(unknown)).await;

        assert!(err.is_err());
    }
}

mod subtasks {
    use super::*;

    async fn nw_view(site: &Site, mode: SubtaskMode) -> (i64, i64) {
        let (space, view) = site.nw().await;
        view_set_subtasks(site.db(), view, mode).await.unwrap();
        (space, view)
    }

    async fn level_view(site: &Site, name: &str, mode: SubtaskMode) -> (i64, i64) {
        let space = site.nw_space().await;
        let list = number(
            site.db(),
            format!("SELECT id FROM filter_list WHERE name = '{name}' AND parent_id = {space}"),
        )
        .await;
        let view = site.first_view(list).await;
        view_set_subtasks(site.db(), view, mode).await.unwrap();
        (list, view)
    }

    async fn column_of(site: &Site, column: &str, key: &str) -> String {
        text(
            site.db(),
            format!("SELECT {column} FROM cache.issue WHERE key = '{key}'"),
        )
        .await
    }

    fn subtask_keys(data: &ViewData) -> Vec<String> {
        let mut keys: Vec<String> = data
            .rows
            .values()
            .filter(|row| row.is_subtask)
            .map(|row| row.key.clone())
            .collect();
        keys.sort();
        keys
    }

    fn has(data: &ViewData, key: &str) -> bool {
        data.rows.values().any(|row| row.key == key)
    }

    fn group_holding<'a>(data: &'a ViewData, key: &str) -> &'a Group {
        data.groups
            .iter()
            .find(|group| group_keys(data, group).iter().any(|k| k == key))
            .unwrap_or_else(|| panic!("no group holds {key}"))
    }

    /// The nested rows listed right after `root` in its group, with their depth.
    fn subtree(data: &ViewData, root: &str) -> Vec<(String, u8)> {
        let depth = row_of(data, root).depth;
        group_keys(data, group_holding(data, root))
            .into_iter()
            .skip_while(|key| key != root)
            .skip(1)
            .map(|key| row_of(data, &key))
            .take_while(|row| row.depth > depth)
            .map(|row| (row.key.clone(), row.depth))
            .collect()
    }

    fn nested(rows: &[(&str, u8)]) -> Vec<(String, u8)> {
        rows.iter()
            .map(|(key, depth)| (key.to_string(), *depth))
            .collect()
    }

    fn sorted(keys: &[&str]) -> Vec<String> {
        let mut keys: Vec<String> = keys.iter().map(|key| key.to_string()).collect();
        keys.sort();
        keys
    }

    /// The Epics filter list of the Website relaunch Space, ordered by key and grouped by status.
    async fn epics_view(site: &Site, mode: SubtaskMode) -> (i64, i64) {
        let (list, view) = level_view(site, "Epics", mode).await;
        sort_by_key(site, view, false).await;
        view_set_group(site.db(), view, GroupBy::Status)
            .await
            .unwrap();
        (list, view)
    }

    /// Keys of the epics and everything below them, narrowed by an extra SQL condition.
    async fn epic_family(site: &Site, extra: &str) -> Vec<String> {
        let mut keys = strings(
            site.db(),
            format!(
                "WITH RECURSIVE family(id, depth) AS (
                   SELECT id, 0 FROM cache.issue WHERE issue_type = 'Epic' AND gone = 0
                   UNION ALL
                   SELECT c.id, f.depth + 1 FROM family f JOIN cache.issue c ON c.parent_id = f.id
                   WHERE c.gone = 0 AND f.depth < 5)
                 SELECT DISTINCT key FROM cache.issue WHERE id IN (SELECT id FROM family) {extra}"
            ),
        )
        .await;
        keys.sort();
        keys
    }

    async fn reparent(site: &Site, child: &str, parent: &str) {
        let (child, parent) = (child.to_string(), parent.to_string());
        site.db()
            .write(move |tx, _| {
                tx.execute(
                    "UPDATE cache.issue
                     SET parent_id = (SELECT id FROM cache.issue WHERE key = ?2) WHERE key = ?1",
                    [&child, &parent],
                )?;
                Ok(())
            })
            .await
            .unwrap();
    }

    fn ids_in_groups(data: &ViewData) -> Vec<String> {
        data.groups
            .iter()
            .flat_map(|group| group.row_ids.clone())
            .collect()
    }

    fn assert_each_issue_once(data: &ViewData) {
        let mut ids = ids_in_groups(data);
        ids.sort();
        let total = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), total, "an issue is listed twice");
        assert_eq!(total, data.rows.len());
    }

    fn only(condition: Condition) -> Filter {
        Filter {
            conditions: vec![condition],
        }
    }

    fn mine() -> Narrowing {
        Narrowing {
            me: true,
            ..Narrowing::default()
        }
    }

    fn mine_with(rules: &[MeMatch]) -> Narrowing {
        Narrowing {
            me: true,
            me_rules: rules
                .iter()
                .map(|rule| MeRule {
                    rule: rule.clone(),
                    on: true,
                })
                .collect(),
            ..Narrowing::default()
        }
    }

    fn reporter_rule() -> MeMatch {
        MeMatch::Field {
            field: "reporter".into(),
        }
    }

    async fn sort_by_key(site: &Site, view: i64, descending: bool) {
        view_set_sort(
            site.db(),
            view,
            Sort {
                by: SortBy::Key,
                descending,
            },
        )
        .await
        .unwrap();
    }

    mod hidden {
        use super::*;

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn is_the_mode_of_a_view_nobody_changed_and_shows_exactly_the_results() {
            let site = Site::new().await;

            let data = site.nw_data(Narrowing::default()).await;

            assert_eq!(data.subtasks, SubtaskMode::Hidden);
            assert!(has(&data, "NW-1059"));
            assert!(
                data.rows
                    .values()
                    .all(|row| !row.is_subtask && row.depth == 0)
            );
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn me_with_the_reporter_rule_keeps_the_rows_assigned_to_or_reported_by_me() {
            let site = Site::new().await;
            let everyone = site.nw_data(Narrowing::default()).await;
            let mine: Vec<String> = strings(
                site.db(),
                format!(
                    "SELECT key FROM cache.issue
                     WHERE assignee_id = '{ME_ACCOUNT_ID}' OR reporter_id = '{ME_ACCOUNT_ID}'"
                ),
            )
            .await;
            let mut expected: Vec<String> = sorted_keys(&everyone)
                .into_iter()
                .filter(|key| mine.contains(key))
                .collect();
            expected.sort();

            let data = site.nw_data(mine_with(&[reporter_rule()])).await;

            assert_eq!(sorted_keys(&data), expected);
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn me_without_rules_keeps_only_the_rows_assigned_to_me() {
            let site = Site::new().await;

            let data = site.nw_data(mine_with(&[])).await;

            assert!(
                data.rows
                    .values()
                    .all(|row| is_assigned_to(row, ME_ACCOUNT_ID))
            );
            assert_consistent(&data);
        }

        /// Resolved as the commands do, against the app's default rules (all off).
        fn with_view_rules(me: bool, me_on: Option<Vec<MeMatch>>) -> Narrowing {
            let mut narrowing = Narrowing {
                me,
                me_on,
                ..Narrowing::default()
            };
            narrowing.me_rules =
                narrowing.resolve_me_rules(&taskboard_lib::me_mode::default_rules());
            narrowing
        }

        /// Adds a comment mentioning me to a top-level NW issue assigned to someone else; returns its key.
        async fn mention_me_on_an_issue_of_someone_else(site: &Site) -> String {
            let key = strings(
                site.db(),
                format!(
                    "SELECT key FROM cache.issue
                     WHERE project_id = '{NW}' AND gone = 0 AND type_is_subtask = 0
                       AND parent_id IS NULL AND COALESCE(assignee_id, '') != '{ME_ACCOUNT_ID}'
                       AND COALESCE(reporter_id, '') != '{ME_ACCOUNT_ID}'
                     ORDER BY key LIMIT 1"
                ),
            )
            .await
            .remove(0);
            let body = serde_json::json!({"type": "doc", "version": 1, "content": [
                {"type": "paragraph", "content": [
                    {"type": "mention", "attrs": {"id": ME_ACCOUNT_ID, "text": "@Alex"}}
                ]}
            ]})
            .to_string();
            let issue = key.clone();
            site.db()
                .write(move |tx, _| {
                    tx.execute(
                        "INSERT INTO cache.comment (id, issue_id, body_adf, created_at, updated_at)
                         SELECT 'c-view-rules', id, ?2, '2026-10-02T09:00:00Z', '2026-10-02T09:00:00Z'
                         FROM cache.issue WHERE key = ?1",
                        rusqlite::params![issue, body],
                    )?;
                    Ok(())
                })
                .await
                .unwrap();
            key
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_view_in_me_mode_with_the_mentioned_rule_shows_issues_mentioning_me_though_the_app_has_it_off()
         {
            let site = Site::new().await;
            let mentioned = mention_me_on_an_issue_of_someone_else(&site).await;

            let own = site
                .nw_data(with_view_rules(true, Some(vec![MeMatch::Mentioned])))
                .await;
            let apps = site.nw_data(with_view_rules(true, None)).await;

            assert!(has(&own, &mentioned));
            assert!(!has(&apps, &mentioned));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_view_in_me_mode_with_an_empty_rule_list_shows_only_the_assigned_issues() {
            let site = Site::new().await;
            mention_me_on_an_issue_of_someone_else(&site).await;

            let data = site.nw_data(with_view_rules(true, Some(vec![]))).await;

            assert!(!data.rows.is_empty());
            assert!(
                data.rows
                    .values()
                    .all(|row| is_assigned_to(row, ME_ACCOUNT_ID))
            );
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_view_not_in_me_mode_is_not_narrowed_by_the_rules_it_saved() {
            let site = Site::new().await;
            let everyone = site.nw_data(Narrowing::default()).await;

            let data = site
                .nw_data(with_view_rules(false, Some(vec![MeMatch::Mentioned])))
                .await;

            assert_eq!(sorted_keys(&data), sorted_keys(&everyone));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_row_counts_its_direct_children_of_any_type_done_ones_included() {
            let site = Site::new().await;

            let data = site.nw_data(Narrowing::default()).await;

            for (key, count) in [
                ("NW-1020", 9),
                ("NW-1042", 4),
                ("NW-1047", 2),
                ("NW-1038", 1),
                ("NW-1049", 1),
                ("NW-1051", 0),
                ("NW-1043", 0),
            ] {
                assert_eq!(row_of(&data, key).child_count, count, "{key}");
            }
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn the_child_count_ignores_the_views_filter() {
            let site = Site::new().await;
            let (space, view) = site.nw().await;
            view_set_filter(
                site.db(),
                viewer(),
                view,
                only(Condition::is(Field::Type, "Story")),
            )
            .await
            .unwrap();

            let data = site.data(space, view, Narrowing::default()).await;

            assert_eq!(row_of(&data, "NW-1042").child_count, 4);
            assert!(!has(&data, "NW-1043"));
            assert!(data.rows.values().all(|row| !row.is_subtask));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn an_issue_of_the_jira_subtask_type_that_matches_the_filter_is_a_normal_row() {
            let site = Site::new().await;
            let (space, view) = site.nw().await;
            view_set_filter(
                site.db(),
                viewer(),
                view,
                only(Condition::is(Field::Type, "Subtask")),
            )
            .await
            .unwrap();

            let data = site.data(space, view, Narrowing::default()).await;

            let mut expected = strings(
                site.db(),
                format!(
                    "SELECT key FROM cache.issue
                     WHERE project_id = '{NW}' AND gone = 0 AND issue_type = 'Subtask'"
                ),
            )
            .await;
            expected.sort();
            assert!(expected.len() > 1);
            assert_eq!(sorted_keys(&data), expected);
            assert!(
                data.rows
                    .values()
                    .all(|row| !row.is_subtask && row.depth == 0 && row.parent_id.is_some())
            );
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_row_carries_the_parent_of_any_issue_type() {
            let site = Site::new().await;

            let data = site.nw_data(Narrowing::default()).await;

            let epic = site.issue_id("NW-1020").await;
            let story = site.issue_id("NW-1042").await;
            assert_eq!(row_of(&data, "NW-1020").parent_id, None);
            assert_eq!(row_of(&data, "NW-1042").parent_id, Some(epic));
            assert_eq!(row_of(&data, "NW-1043").parent_id, Some(story));
            assert!(!row_of(&data, "NW-1042").is_subtask);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn an_epics_list_shows_just_the_epics_with_their_children_counted() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hidden).await;

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(
                sorted_keys(&data),
                ["NW-1002", "NW-1003", "NW-1004", "NW-1005", "NW-1020"]
            );
            for (key, count) in [
                ("NW-1002", 4),
                ("NW-1003", 3),
                ("NW-1004", 4),
                ("NW-1005", 4),
                ("NW-1020", 9),
            ] {
                assert_eq!(row_of(&data, key).child_count, count, "{key}");
            }
            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, 5);
            assert_consistent(&data);
        }
    }

    mod list {
        use super::*;

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn shows_the_results_and_every_descendant_the_filter_would_drop() {
            let site = Site::new().await;
            let (list, view) = level_view(&site, "Current sprint", SubtaskMode::List).await;

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(data.subtasks, SubtaskMode::List);
            for key in ["NW-1060", "NW-1061", "NW-1063", "NW-1064"] {
                assert!(has(&data, key), "{key}");
            }
            assert!(!row_of(&data, "NW-1060").is_subtask);
            for key in ["NW-1059", "NW-1062"] {
                assert!(row_of(&data, key).is_subtask, "{key}");
            }
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn an_epics_list_shows_the_epics_and_all_their_descendants_flat() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::List).await;

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(sorted_keys(&data), epic_family(&site, "").await);
            let epics = ["NW-1002", "NW-1003", "NW-1004", "NW-1005", "NW-1020"];
            assert!(data.rows.len() > epics.len());
            for row in data.rows.values() {
                assert_eq!(
                    row.is_subtask,
                    !epics.contains(&row.key.as_str()),
                    "{}",
                    row.key
                );
                assert_eq!(row.depth, 0, "{}", row.key);
            }
            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, data.rows.len());
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn groups_every_descendant_by_its_own_status() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::List).await;

            let data = site.data(list, view, Narrowing::default()).await;

            for key in ["NW-1033", "NW-1029", "NW-1042", "NW-1063"] {
                assert_eq!(
                    group_holding(&data, key).key,
                    column_of(&site, "status_id", key).await,
                    "{key}"
                );
            }
            assert_ne!(
                group_holding(&data, "NW-1033").key,
                group_holding(&data, "NW-1002").key
            );
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_row_carries_its_parent_whether_or_not_it_is_a_subtask() {
            let site = Site::new().await;
            let (list, view) = level_view(&site, "Current sprint", SubtaskMode::List).await;

            let data = site.data(list, view, Narrowing::default()).await;

            let story = site.issue_id("NW-1042").await;
            let epic = site.issue_id("NW-1020").await;
            let descendant = row_of(&data, "NW-1059");
            assert_eq!(descendant.parent_id.as_deref(), Some(story.as_str()));
            assert!(descendant.is_subtask);
            let matching_child = row_of(&data, "NW-1060");
            assert_eq!(matching_child.parent_id.as_deref(), Some(story.as_str()));
            assert!(!matching_child.is_subtask);
            let result = row_of(&data, "NW-1042");
            assert_eq!(result.parent_id.as_deref(), Some(epic.as_str()));
            assert!(!result.is_subtask);
            assert_eq!(result.child_count, 4);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn groups_a_subtask_by_its_own_assignee() {
            let site = Site::new().await;
            let (list, view) = level_view(&site, "Current sprint", SubtaskMode::List).await;
            view_set_group(site.db(), view, GroupBy::Assignee)
                .await
                .unwrap();

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(
                group_holding(&data, "NW-1060").key,
                column_of(&site, "assignee_id", "NW-1060").await
            );
            assert_eq!(group_holding(&data, "NW-1042").key, ME_ACCOUNT_ID);
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn group_counts_count_every_row() {
            let site = Site::new().await;
            let (list, view) = level_view(&site, "Current sprint", SubtaskMode::List).await;

            let data = site.data(list, view, Narrowing::default()).await;

            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, data.rows.len());
            assert!(!subtask_keys(&data).is_empty());
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn me_with_the_reporter_rule_applies_it_to_every_row() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::List).await;

            let data = site.data(list, view, mine_with(&[reporter_rule()])).await;

            let extra =
                format!("AND (assignee_id = '{ME_ACCOUNT_ID}' OR reporter_id = '{ME_ACCOUNT_ID}')");
            assert_eq!(sorted_keys(&data), epic_family(&site, &extra).await);
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn me_with_the_subtasks_rule_also_keeps_the_subtasks_of_my_issues() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::List).await;

            let data = site.data(list, view, mine_with(&[MeMatch::Subtasks])).await;

            let extra = format!(
                "AND (assignee_id = '{ME_ACCOUNT_ID}' OR (type_is_subtask = 1 AND parent_id IN
                   (SELECT id FROM cache.issue WHERE assignee_id = '{ME_ACCOUNT_ID}')))"
            );
            assert_eq!(sorted_keys(&data), epic_family(&site, &extra).await);
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn applies_me_to_every_row_on_its_own_descendants_included() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::List).await;

            let data = site.data(list, view, mine()).await;

            let extra = format!("AND assignee_id = '{ME_ACCOUNT_ID}'");
            assert_eq!(sorted_keys(&data), epic_family(&site, &extra).await);
            assert!(row_of(&data, "NW-1043").is_subtask);
            assert!(has(&data, "NW-1002"));
            for key in ["NW-1003", "NW-1061"] {
                assert!(!has(&data, key), "{key}");
            }
            assert!(
                data.rows
                    .values()
                    .all(|row| row.assignees.first().map(|p| p.account_id.as_str())
                        == Some(ME_ACCOUNT_ID))
            );
            assert_consistent(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn applies_the_text_to_every_row_on_its_own_descendants_included() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::List).await;

            let data = site.data(list, view, narrowing_text("postcode")).await;

            assert_eq!(
                sorted_keys(&data),
                sorted(&["NW-1042", "NW-1043", "NW-1045", "NW-1059", "NW-1060"])
            );
            assert!(data.rows.values().all(|row| row.is_subtask));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn applies_the_views_filter_to_the_results_only() {
            let site = Site::new().await;
            let (space, view) = nw_view(&site, SubtaskMode::List).await;
            view_set_filter(
                site.db(),
                viewer(),
                view,
                only(Condition::is(Field::Type, "Story")),
            )
            .await
            .unwrap();

            let data = site.data(space, view, Narrowing::default()).await;

            assert_eq!(
                subtask_keys(&data),
                ["NW-1043", "NW-1045", "NW-1059", "NW-1060", "NW-1064"]
            );
            assert!(!row_of(&data, "NW-1042").is_subtask);
            assert!(!has(&data, "NW-1061"));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn an_epic_narrowing_brings_in_the_epics_grandchildren_as_subtasks() {
            let site = Site::new().await;
            let (space, view) = nw_view(&site, SubtaskMode::List).await;
            let epic = site.issue_id("NW-1020").await;

            let data = site
                .data(
                    space,
                    view,
                    Narrowing {
                        epic: Some(epic),
                        ..Narrowing::default()
                    },
                )
                .await;

            assert_eq!(
                subtask_keys(&data),
                [
                    "NW-1043", "NW-1045", "NW-1059", "NW-1060", "NW-1061", "NW-1062", "NW-1063"
                ]
            );
            assert_eq!(data.rows.len(), 16);
            assert!(!row_of(&data, "NW-1042").is_subtask);
            assert_consistent(&data);
        }
    }

    mod hierarchy {
        use super::*;

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn an_epic_is_followed_by_all_its_descendants_depth_first_unfiltered() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(data.subtasks, SubtaskMode::Hierarchy);
            assert_eq!(
                subtree(&data, "NW-1020"),
                nested(&[
                    ("NW-1021", 1),
                    ("NW-1024", 1),
                    ("NW-1026", 1),
                    ("NW-1031", 1),
                    ("NW-1035", 1),
                    ("NW-1038", 1),
                    ("NW-1063", 2),
                    ("NW-1042", 1),
                    ("NW-1043", 2),
                    ("NW-1045", 2),
                    ("NW-1059", 2),
                    ("NW-1060", 2),
                    ("NW-1047", 1),
                    ("NW-1061", 2),
                    ("NW-1062", 2),
                    ("NW-1051", 1),
                ])
            );
            assert_eq!(
                subtree(&data, "NW-1002"),
                nested(&[
                    ("NW-977", 1),
                    ("NW-1029", 1),
                    ("NW-1033", 1),
                    ("NW-1049", 1),
                    ("NW-1064", 2),
                ])
            );
            assert_eq!(sorted_keys(&data), epic_family(&site, "").await);
            assert_each_issue_once(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_view_filtered_to_one_issue_id_shows_that_epic_with_its_children_beneath_it() {
            let site = Site::new().await;
            let (space, view) = nw_view(&site, SubtaskMode::Hierarchy).await;
            sort_by_key(&site, view, false).await;
            view_set_filter(
                site.db(),
                viewer(),
                view,
                only(Condition::new(
                    Field::IssueKey,
                    Op::In,
                    Some(Value::Many(vec!["nw-1020".into()])),
                )),
            )
            .await
            .unwrap();

            let data = site.data(space, view, Narrowing::default()).await;

            assert_eq!(row_of(&data, "NW-1020").depth, 0);
            assert_eq!(
                subtree(&data, "NW-1020"),
                nested(&[
                    ("NW-1021", 1),
                    ("NW-1024", 1),
                    ("NW-1026", 1),
                    ("NW-1031", 1),
                    ("NW-1035", 1),
                    ("NW-1038", 1),
                    ("NW-1063", 2),
                    ("NW-1042", 1),
                    ("NW-1043", 2),
                    ("NW-1045", 2),
                    ("NW-1059", 2),
                    ("NW-1060", 2),
                    ("NW-1047", 1),
                    ("NW-1061", 2),
                    ("NW-1062", 2),
                    ("NW-1051", 1),
                ])
            );
            assert_eq!(data.rows.len(), 17);
            assert_each_issue_once(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn the_descendants_take_the_group_of_their_root_and_the_count_is_roots_only() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, Narrowing::default()).await;

            let epic_group = group_holding(&data, "NW-1002").key.clone();
            for key in ["NW-1033", "NW-1029", "NW-1064"] {
                assert_eq!(group_holding(&data, key).key, epic_group, "{key}");
            }
            assert_ne!(column_of(&site, "status_id", "NW-1033").await, epic_group);
            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, 5);
            for group in &data.groups {
                let roots = group_keys(&data, group)
                    .iter()
                    .filter(|key| row_of(&data, key).depth == 0)
                    .count();
                assert_eq!(group.count, roots, "{}", group.label);
            }
            assert!(
                data.groups
                    .iter()
                    .all(|group| group.row_ids.len() > group.count)
            );
            assert!(data.rows.values().all(|row| !row.is_subtask));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn rows_carry_their_depth_parent_and_child_count_in_the_page_shape() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, Narrowing::default()).await;

            let story = site.issue_id("NW-1042").await;
            let value = serde_json::to_value(row_of(&data, "NW-1043")).unwrap();
            assert_eq!(value["depth"], 2);
            assert_eq!(value["parentId"], story.as_str());
            assert_eq!(value["childCount"], 0);
            assert_eq!(
                serde_json::to_value(row_of(&data, "NW-1042")).unwrap()["childCount"],
                4
            );
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_result_below_another_result_nests_once_instead_of_being_a_root() {
            let site = Site::new().await;
            let (space, view) = nw_view(&site, SubtaskMode::Hierarchy).await;
            sort_by_key(&site, view, false).await;

            let data = site.data(space, view, Narrowing::default()).await;

            let roots = number(
                site.db(),
                format!(
                    "SELECT COUNT(*) FROM cache.issue
                     WHERE project_id = '{NW}' AND gone = 0 AND parent_id IS NULL"
                ),
            )
            .await;
            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted as i64, roots);
            assert_each_issue_once(&data);
            assert_eq!(
                data.rows.len() as i64,
                number(
                    site.db(),
                    format!(
                        "SELECT COUNT(*) FROM cache.issue WHERE project_id = '{NW}' AND gone = 0"
                    )
                )
                .await
            );
            assert_eq!(row_of(&data, "NW-1042").depth, 1);
            assert_eq!(row_of(&data, "NW-1043").depth, 2);
            assert_eq!(row_of(&data, "NW-1020").depth, 0);
            assert!(subtree(&data, "NW-1020").contains(&("NW-1042".to_string(), 1)));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_child_whose_parent_is_not_a_result_stays_a_root_with_its_unfiltered_children() {
            let site = Site::new().await;
            let (list, view) = level_view(&site, "Open bugs", SubtaskMode::Hierarchy).await;
            sort_by_key(&site, view, false).await;

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(
                sorted_keys(&data),
                sorted(&["NW-1038", "NW-1050", "NW-1053", "NW-1063"])
            );
            for key in ["NW-1038", "NW-1050", "NW-1053"] {
                assert_eq!(row_of(&data, key).depth, 0, "{key}");
            }
            assert_eq!(subtree(&data, "NW-1038"), nested(&[("NW-1063", 1)]));
            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, 3);
            assert!(!has(&data, "NW-1042"));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn siblings_follow_the_views_sort_at_every_level() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;
            sort_by_key(&site, view, true).await;

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(
                subtree(&data, "NW-1020"),
                nested(&[
                    ("NW-1051", 1),
                    ("NW-1047", 1),
                    ("NW-1062", 2),
                    ("NW-1061", 2),
                    ("NW-1042", 1),
                    ("NW-1060", 2),
                    ("NW-1059", 2),
                    ("NW-1045", 2),
                    ("NW-1043", 2),
                    ("NW-1038", 1),
                    ("NW-1063", 2),
                    ("NW-1035", 1),
                    ("NW-1031", 1),
                    ("NW-1026", 1),
                    ("NW-1024", 1),
                    ("NW-1021", 1),
                ])
            );
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn me_narrows_the_roots_and_keeps_their_whole_subtree() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, mine()).await;

            assert_eq!(
                sorted_keys(&data),
                sorted(&[
                    "NW-1002", "NW-977", "NW-1029", "NW-1033", "NW-1049", "NW-1064"
                ])
            );
            assert_ne!(
                row_of(&data, "NW-1064").assignees[0].account_id,
                ME_ACCOUNT_ID
            );
            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, 1);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn the_text_narrows_the_roots_and_keeps_their_whole_subtree() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, narrowing_text("checkout")).await;

            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, 1);
            assert_eq!(data.rows.len(), 17);
            assert_eq!(subtree(&data, "NW-1020").len(), 16);
            assert!(has(&data, "NW-1061"));
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_text_only_a_descendant_matches_shows_nothing() {
            let site = Site::new().await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, narrowing_text("postcode")).await;

            assert!(data.groups.is_empty());
            assert!(data.rows.is_empty());
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn an_epic_narrowing_nests_the_grandchildren_under_the_epics_children() {
            let site = Site::new().await;
            let (space, view) = nw_view(&site, SubtaskMode::Hierarchy).await;
            sort_by_key(&site, view, false).await;
            let epic = site.issue_id("NW-1020").await;

            let data = site
                .data(
                    space,
                    view,
                    Narrowing {
                        epic: Some(epic),
                        ..Narrowing::default()
                    },
                )
                .await;

            assert_eq!(data.rows.len(), 16);
            let counted: usize = data.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, 9);
            assert_eq!(
                subtree(&data, "NW-1042"),
                nested(&[
                    ("NW-1043", 1),
                    ("NW-1045", 1),
                    ("NW-1059", 1),
                    ("NW-1060", 1)
                ])
            );
            assert_each_issue_once(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_cycle_in_the_parent_links_shows_every_issue_once() {
            let site = Site::new().await;
            reparent(&site, "NW-1020", "NW-1042").await;
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;
            let (space, space_view) = nw_view(&site, SubtaskMode::Hierarchy).await;
            sort_by_key(&site, space_view, false).await;

            let epics = site.data(list, view, Narrowing::default()).await;
            let all = site.data(space, space_view, Narrowing::default()).await;

            assert_each_issue_once(&epics);
            assert_eq!(row_of(&epics, "NW-1020").depth, 0);
            assert_eq!(row_of(&epics, "NW-1042").depth, 1);
            assert_eq!(row_of(&epics, "NW-1043").depth, 2);
            let counted: usize = epics.groups.iter().map(|group| group.count).sum();
            assert_eq!(counted, 5);
            assert_each_issue_once(&all);
            assert!(has(&all, "NW-1020") && has(&all, "NW-1042"));
            assert_eq!(row_of(&all, "NW-1020").depth, 0);
            assert_eq!(row_of(&all, "NW-1042").depth, 1);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn two_issues_that_are_each_others_parent_show_once_each() {
            let site = Site::new().await;
            reparent(&site, "NW-1043", "NW-1059").await;
            reparent(&site, "NW-1059", "NW-1043").await;
            let (space, view) = nw_view(&site, SubtaskMode::Hierarchy).await;
            sort_by_key(&site, view, false).await;

            let data = site.data(space, view, Narrowing::default()).await;

            assert_each_issue_once(&data);
            assert!(has(&data, "NW-1043") && has(&data, "NW-1059"));
            assert_eq!(
                data.rows.len() as i64,
                number(
                    site.db(),
                    format!(
                        "SELECT COUNT(*) FROM cache.issue WHERE project_id = '{NW}' AND gone = 0"
                    )
                )
                .await
            );
            assert_eq!(
                [
                    row_of(&data, "NW-1043").depth,
                    row_of(&data, "NW-1059").depth
                ]
                .iter()
                .filter(|depth| **depth == 0)
                .count(),
                1
            );
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn a_chain_deeper_than_five_levels_shows_five_below_its_root() {
            let site = Site::new().await;
            let chain = [
                "NW-1005", "NW-1055", "NW-1056", "NW-1058", "NW-1041", "NW-1040", "NW-1039",
                "NW-1053", "NW-1050",
            ];
            for pair in chain.windows(2) {
                reparent(&site, pair[1], pair[0]).await;
            }
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, Narrowing::default()).await;

            assert_eq!(
                subtree(&data, "NW-1005"),
                nested(&[
                    ("NW-1055", 1),
                    ("NW-1056", 2),
                    ("NW-1058", 3),
                    ("NW-1041", 4),
                    ("NW-1040", 5),
                ])
            );
            for key in ["NW-1039", "NW-1053", "NW-1050"] {
                assert!(!has(&data, key), "{key}");
            }
            assert_each_issue_once(&data);
        }

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn an_epic_with_a_hundred_children_loads_with_all_of_them_nested() {
            let site = Site::new().await;
            site.db()
                .write(|tx, _| {
                    tx.execute_batch(
                        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 100)
                         INSERT INTO cache.issue (id, key, project_id, summary, issue_type, status_id,
                           status_category, created_at, updated_at, synced_at, parent_id)
                         SELECT 'bulk-' || n.i, 'NW-' || (9000 + n.i), s.project_id, 'Bulk task ' || n.i,
                           'Task', s.status_id, s.status_category, s.created_at, s.updated_at,
                           s.synced_at, (SELECT id FROM cache.issue WHERE key = 'NW-1003')
                         FROM n, cache.issue s WHERE s.key = 'NW-1044'",
                    )?;
                    Ok(())
                })
                .await
                .unwrap();
            let (list, view) = epics_view(&site, SubtaskMode::Hierarchy).await;

            let data = site.data(list, view, Narrowing::default()).await;

            let below = subtree(&data, "NW-1003");
            assert_eq!(below.len(), 103);
            assert!(below.iter().all(|(_, depth)| *depth == 1));
            assert_eq!(row_of(&data, "NW-1003").child_count, 103);
            assert_each_issue_once(&data);
        }
    }

    mod board {
        use super::*;

        #[tokio::test]
        #[ignore = "syncs the demo site into a temp database"]
        async fn always_shows_the_results_as_flat_cards_whatever_the_views_mode() {
            let site = Site::new().await;
            let (space, view) = site.nw().await;
            let hidden = view_board(site.db(), viewer(), space, view, Narrowing::default())
                .await
                .unwrap();

            for mode in [SubtaskMode::Hierarchy, SubtaskMode::List] {
                view_set_subtasks(site.db(), view, mode).await.unwrap();

                let board = view_board(site.db(), viewer(), space, view, Narrowing::default())
                    .await
                    .unwrap();

                assert!(
                    board
                        .rows
                        .values()
                        .all(|row| !row.is_subtask && row.depth == 0),
                    "{mode:?}"
                );
                assert_eq!(board, hidden, "{mode:?}");
            }
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_view_data_says_which_mode_the_rows_follow() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;

        for (mode, name) in [
            (SubtaskMode::Hidden, "hidden"),
            (SubtaskMode::Hierarchy, "hierarchy"),
            (SubtaskMode::List, "list"),
        ] {
            view_set_subtasks(site.db(), view, mode).await.unwrap();

            let data = site.data(space, view, Narrowing::default()).await;

            assert_eq!(data.subtasks, mode, "{name}");
            assert_eq!(
                serde_json::to_value(&data).unwrap()["subtasks"],
                serde_json::json!(name)
            );
        }
    }
}

mod total {
    use super::*;

    async fn nw_with_mode(site: &Site, mode: SubtaskMode) -> (i64, i64) {
        let (space, view) = site.nw().await;
        view_set_subtasks(site.db(), view, mode).await.unwrap();
        (space, view)
    }

    async fn nw_board(site: &Site, narrowing: Narrowing) -> BoardData {
        let (space, view) = site.nw().await;
        view_board(site.db(), viewer(), space, view, narrowing)
            .await
            .unwrap()
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_total_is_the_number_of_rows_it_holds() {
        let site = Site::new().await;

        let data = site.nw_data(Narrowing::default()).await;

        let in_cache = number(
            site.db(),
            format!("SELECT COUNT(*) FROM cache.issue WHERE project_id = '{NW}' AND gone = 0"),
        )
        .await;
        assert_eq!(i64::from(data.total), in_cache);
        assert_eq!(data.total as usize, data.rows.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn narrowing_lowers_the_view_total_to_the_rows_left() {
        let site = Site::new().await;
        let everyone = site.nw_data(Narrowing::default()).await;

        for (label, narrowing) in [
            (
                "me",
                Narrowing {
                    me: true,
                    ..Narrowing::default()
                },
            ),
            ("text", narrowing_text("nw-104")),
            ("person", narrowing_person(JONAS_ACCOUNT_ID)),
        ] {
            let data = site.nw_data(narrowing).await;

            assert!(data.total > 0, "{label}");
            assert!(data.total < everyone.total, "{label}");
            assert_eq!(data.total as usize, data.rows.len(), "{label}");
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_with_nothing_left_has_a_total_of_zero() {
        let site = Site::new().await;

        let data = site.nw_data(narrowing_text("zzzz-no-such-text")).await;

        assert_eq!(data.total, 0);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn subtasks_count_in_the_total_in_list_and_hierarchy_mode() {
        let site = Site::new().await;
        let (space, view) = site.nw().await;
        view_set_filter(
            site.db(),
            viewer(),
            view,
            Filter {
                conditions: vec![Condition::is(Field::Type, "Story")],
            },
        )
        .await
        .unwrap();
        let hidden = site.data(space, view, Narrowing::default()).await;

        for mode in [SubtaskMode::List, SubtaskMode::Hierarchy] {
            view_set_subtasks(site.db(), view, mode).await.unwrap();

            let data = site.data(space, view, Narrowing::default()).await;

            if mode == SubtaskMode::List {
                assert!(data.rows.values().any(|row| row.is_subtask), "{mode:?}");
            }
            assert_eq!(data.total as usize, data.rows.len(), "{mode:?}");
            assert!(data.total > hidden.total, "{mode:?}");
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn narrowing_lowers_the_total_in_list_mode_too() {
        let site = Site::new().await;
        let (space, view) = nw_with_mode(&site, SubtaskMode::List).await;
        let everyone = site.data(space, view, Narrowing::default()).await;

        let mine = site
            .data(
                space,
                view,
                Narrowing {
                    me: true,
                    ..Narrowing::default()
                },
            )
            .await;

        assert!(mine.total > 0);
        assert!(mine.total < everyone.total);
        assert_eq!(mine.total as usize, mine.rows.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_board_total_counts_every_card_including_collapsed_columns() {
        let site = Site::new().await;

        let board = nw_board(&site, Narrowing::default()).await;

        let collapsed: usize = board
            .columns
            .iter()
            .filter(|c| c.collapsed)
            .map(|c| c.ids.len())
            .sum();
        assert!(collapsed > 0);
        assert_eq!(
            board.total as usize,
            board.columns.iter().map(|c| c.ids.len()).sum::<usize>()
        );
        assert_eq!(board.total as usize, board.rows.len());
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn narrowing_lowers_the_board_total_to_the_cards_left() {
        let site = Site::new().await;
        let everyone = nw_board(&site, Narrowing::default()).await;

        for (label, narrowing) in [
            (
                "me",
                Narrowing {
                    me: true,
                    ..Narrowing::default()
                },
            ),
            ("text", narrowing_text("nw-104")),
            ("person", narrowing_person(JONAS_ACCOUNT_ID)),
        ] {
            let board = nw_board(&site, narrowing).await;

            assert!(board.total > 0, "{label}");
            assert!(board.total < everyone.total, "{label}");
            assert_eq!(board.total as usize, board.rows.len(), "{label}");
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_board_with_no_cards_has_a_total_of_zero() {
        let site = Site::new().await;

        let board = nw_board(&site, narrowing_text("zzzz-no-such-text")).await;

        assert_eq!(board.total, 0);
    }
}

mod catalog {
    use super::*;

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_standard_columns_come_first_then_the_opted_in_custom_fields() {
        let site = Site::new().await;
        opt_in(site.db(), &[REVIEWER, STORY_POINTS]).await;

        let columns = columns_catalogue(site.db(), site.everything().await)
            .await
            .unwrap();

        let ids: Vec<&str> = columns.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(
            ids[..12],
            [
                "status",
                "statusType",
                "assignee",
                "reporter",
                "epic",
                "release",
                "priority",
                "labels",
                "sprint",
                "due",
                "lastView",
                "lastInteraction"
            ]
        );
        assert_eq!(columns[1].name, "Status type");
        assert!(columns[..12].iter().all(|c| !c.custom));
        assert!(columns[12..].iter().all(|c| c.custom));
        let reviewer = columns.iter().find(|c| c.id == REVIEWER).unwrap();
        assert_eq!(reviewer.name, "Reviewer");
        assert!(reviewer.custom);
        assert!(ids.contains(&STORY_POINTS));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn without_an_opt_in_only_the_standard_columns_are_offered() {
        let site = Site::new().await;

        let columns = columns_catalogue(site.db(), site.everything().await)
            .await
            .unwrap();

        assert_eq!(columns.len(), 12);
        assert!(columns.iter().all(|c| !c.custom));
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn internal_fields_and_the_sprint_field_are_left_out() {
        let site = Site::new().await;

        let columns = columns_catalogue(site.db(), site.everything().await)
            .await
            .unwrap();

        for id in [
            "customfield_10020",
            "customfield_10017",
            "customfield_10019",
        ] {
            assert!(columns.iter().all(|c| c.id != id), "{id}");
        }
    }
}

mod people {
    use super::*;

    const MARTA_ACCOUNT_ID: &str = "712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e03";

    fn me() -> Me {
        Me {
            account_id: ME_ACCOUNT_ID.into(),
            name: "Alex Morgan".into(),
        }
    }

    fn assignee_in(accounts: &[&str]) -> Filter {
        Filter {
            conditions: vec![Condition::new(
                Field::Assignee,
                Op::In,
                Some(Value::Many(
                    accounts.iter().map(|a| a.to_string()).collect(),
                )),
            )],
        }
    }

    impl Site {
        /// The Website relaunch Space's default view without subtasks, so only its results count.
        async fn nw_listed(&self) -> (i64, i64) {
            let (space, view) = self.nw().await;
            view_set_subtasks(self.db(), view, SubtaskMode::Hidden)
                .await
                .unwrap();
            (space, view)
        }

        /// A list in the Website relaunch Space with these assignees, shown without subtasks.
        async fn list_of_assignees(&self, accounts: &[&str]) -> (i64, i64) {
            let list = list_create(
                self.db(),
                viewer(),
                self.nw_space().await,
                "Assigned".into(),
                Some(assignee_in(accounts)),
            )
            .await
            .unwrap();
            let view = self.first_view(list).await;
            view_set_subtasks(self.db(), view, SubtaskMode::Hidden)
                .await
                .unwrap();
            (list, view)
        }

        async fn people(&self, list: i64, view: i64, narrowing: Narrowing) -> Vec<String> {
            view_people(self.db(), viewer(), Some(me()), list, view, narrowing)
                .await
                .unwrap()
                .into_iter()
                .map(|p| p.account_id)
                .collect()
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_list_condition_leaves_me_and_the_assignees_it_keeps_by_name() {
        let site = Site::new().await;
        let (list, view) = site
            .list_of_assignees(&[MARTA_ACCOUNT_ID, JONAS_ACCOUNT_ID])
            .await;

        let people = site.people(list, view, Narrowing::default()).await;

        assert_eq!(people, [ME_ACCOUNT_ID, JONAS_ACCOUNT_ID, MARTA_ACCOUNT_ID]);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn me_comes_first_with_my_name_even_when_the_view_shows_none_of_my_issues() {
        let site = Site::new().await;
        let (list, view) = site.list_of_assignees(&[JONAS_ACCOUNT_ID]).await;

        let people = view_people(
            site.db(),
            viewer(),
            Some(me()),
            list,
            view,
            Narrowing::default(),
        )
        .await
        .unwrap();

        let named: Vec<(&str, &str)> = people
            .iter()
            .map(|p| (p.account_id.as_str(), p.name.as_str()))
            .collect();
        assert_eq!(
            named,
            [
                (ME_ACCOUNT_ID, "Alex Morgan"),
                (JONAS_ACCOUNT_ID, "Jonas Reiter")
            ]
        );
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_condition_leaves_out_the_assignee_it_excludes() {
        let site = Site::new().await;
        let (space, view) = site.nw_listed().await;
        let before = site.people(space, view, Narrowing::default()).await;
        view_set_filter(
            site.db(),
            viewer(),
            view,
            Filter {
                conditions: vec![Condition::new(
                    Field::Assignee,
                    Op::IsNot,
                    Some(Value::One(JONAS_ACCOUNT_ID.into())),
                )],
            },
        )
        .await
        .unwrap();

        let after = site.people(space, view, Narrowing::default()).await;

        assert!(before.contains(&JONAS_ACCOUNT_ID.to_string()));
        let expected: Vec<String> = before
            .into_iter()
            .filter(|id| id != JONAS_ACCOUNT_ID)
            .collect();
        assert_eq!(after, expected);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_view_draft_decides_who_is_offered() {
        let site = Site::new().await;
        let (space, view) = site.nw_listed().await;

        let people = site
            .people(
                space,
                view,
                Narrowing {
                    view_draft: Some(assignee_in(&[MARTA_ACCOUNT_ID]).conditions),
                    ..Narrowing::default()
                },
            )
            .await;

        assert_eq!(people, [ME_ACCOUNT_ID, MARTA_ACCOUNT_ID]);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn a_picked_person_does_not_shrink_the_choices() {
        let site = Site::new().await;
        let (space, view) = site.nw_listed().await;

        let everyone = site.people(space, view, Narrowing::default()).await;
        let picked = site
            .people(space, view, narrowing_person(JONAS_ACCOUNT_ID))
            .await;

        assert!(everyone.len() > 2);
        assert_eq!(picked, everyone);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn me_mode_leaves_only_me() {
        let site = Site::new().await;
        let (space, view) = site.nw_listed().await;

        let people = site
            .people(
                space,
                view,
                Narrowing {
                    me: true,
                    ..Narrowing::default()
                },
            )
            .await;

        assert_eq!(people, [ME_ACCOUNT_ID]);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_choices_of_a_view_of_another_list_are_not_found() {
        let site = Site::new().await;
        let (_, view) = site.nw().await;
        let everything = site.everything().await;

        let err = view_people(
            site.db(),
            viewer(),
            Some(me()),
            everything,
            view,
            Narrowing::default(),
        )
        .await
        .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }
}
