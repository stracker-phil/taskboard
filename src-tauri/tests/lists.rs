//! The sidebar tree and the view tabs on temp folders: the defaults a tracked project gets, the
//! counts on the demo site synced from the in-process fake Jira, ancestor filtering and the edits that keep
//! positions dense.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::Row;
use serde_json::json;
use tempfile::TempDir;

use taskboard_lib::activity::issue_viewed;
use taskboard_lib::connection::{
    ConnectionInput, JiraAccess, fetch_versions, refresh_projects, save, track_project,
};
use taskboard_lib::db::Db;
use taskboard_lib::error::{AppError, ErrorKind};
use taskboard_lib::filter::{Condition, Field, Filter, Op, Value};
use taskboard_lib::jira::{Limiter, TokenKind};
use taskboard_lib::lists::{
    Kind, LIST_VIEW, ListConditions, ListNode, LockedCondition, SidebarTree, SpaceNode,
    SpaceUpdate, ValueKind, Viewer, ensure_tracked_spaces, filter_options, list_conditions,
    list_create, list_delete, list_duplicate, list_match_count, list_move, list_rename,
    list_set_filter, list_set_look, list_set_window, sidebar_tree, space_move, space_set_accent,
    space_update,
};
use taskboard_lib::look::Accent;
use taskboard_lib::secrets::MemorySecrets;
use taskboard_lib::store::settings::SettingsStore;
use taskboard_lib::sync::{Emit, SyncContext, full_sync};
use taskboard_lib::test_support::demo::{DEMO_NOW, ME_EMAIL};
use taskboard_lib::test_support::fake_jira::{DEMO_TOKEN, FakeJira};
use taskboard_lib::test_support::temp_config_dir;
use taskboard_lib::views::{
    DEFAULT_COLUMNS, GroupBy, IssueOpening, Layout, Narrowing, Sort, SortBy, SubtaskMode, View,
    seed_only_mine, space_default_columns, view_create, view_delete, view_duplicate, view_move,
    view_rename, view_rows, view_set_column_collapsed, view_set_columns, view_set_filter,
    view_set_group, view_set_inline_labels, view_set_layout, view_set_look, view_set_me_rules,
    view_set_only_mine, view_set_open_with, view_set_person, view_set_sort, view_set_subtasks,
    view_set_widths, view_set_wrap, views_of,
};

const ME_ACCOUNT_ID: &str = "712020:5a1e0c3f-8d2b-4f61-9c7e-1b2a3c4d5e01";
const REVIEWER: &str = "customfield_10071";
const PROJECT_IDS: [&str; 5] = ["10001", "10002", "10003", "10004", "10005"];
const NW: &str = "10001";
const NWS: &str = "10002";

fn viewer(me: Option<&str>) -> Viewer {
    Viewer {
        me: me.map(String::from),
        time_zone: Some("Europe/Berlin".into()),
        now: DEMO_NOW.parse::<DateTime<Utc>>().unwrap(),
    }
}

fn filter(conditions: Vec<Condition>) -> Filter {
    Filter { conditions }
}

fn bugs() -> Filter {
    filter(vec![Condition::is(Field::Type, "Bug")])
}

async fn rows<T: Send + 'static>(
    db: &Db,
    sql: impl Into<String>,
    map: fn(&Row<'_>) -> rusqlite::Result<T>,
) -> Vec<T> {
    let sql = sql.into();
    db.read(move |conn| {
        let mut query = conn.prepare(&sql)?;
        let found = query.query_map([], map)?.collect::<Result<Vec<_>, _>>()?;
        Ok(found)
    })
    .await
    .unwrap()
}

async fn number(db: &Db, sql: impl Into<String>) -> i64 {
    rows(db, sql, |row| row.get::<_, i64>(0)).await[0]
}

async fn text(db: &Db, sql: impl Into<String>) -> String {
    rows(db, sql, |row| row.get::<_, String>(0)).await.remove(0)
}

async fn execute(db: &Db, sql: &'static str) {
    db.write(move |tx, _| {
        tx.execute_batch(sql)?;
        Ok(())
    })
    .await
    .unwrap();
}

fn assert_dense(positions: &[i64]) {
    let expected: Vec<i64> = (0..positions.len() as i64).collect();
    assert_eq!(positions, expected);
}

/// `(name, position)` of the filter lists under a parent, in position order.
async fn children(db: &Db, parent: i64) -> Vec<(String, i64)> {
    rows(
        db,
        format!(
            "SELECT name, position FROM filter_list WHERE parent_id = {parent} ORDER BY position"
        ),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .await
}

fn names(pairs: &[(String, i64)]) -> Vec<&str> {
    pairs.iter().map(|(name, _)| name.as_str()).collect()
}

fn positions(pairs: &[(String, i64)]) -> Vec<i64> {
    pairs.iter().map(|(_, position)| *position).collect()
}

async fn space_node_id(db: &Db, project_id: &str) -> i64 {
    number(
        db,
        format!("SELECT id FROM filter_list WHERE kind = 'space' AND project_id = '{project_id}'"),
    )
    .await
}

async fn node_id(db: &Db, kind: &str) -> i64 {
    number(
        db,
        format!("SELECT id FROM filter_list WHERE kind = '{kind}'"),
    )
    .await
}

async fn list_id(db: &Db, name: &str) -> i64 {
    number(
        db,
        format!("SELECT id FROM filter_list WHERE name = '{name}'"),
    )
    .await
}

fn find_space<'a>(tree: &'a SidebarTree, key: &str) -> &'a SpaceNode {
    tree.spaces
        .iter()
        .find(|space| space.key == key)
        .unwrap_or_else(|| panic!("no Space {key}"))
}

fn find_list<'a>(space: &'a SpaceNode, name: &str) -> &'a ListNode {
    space
        .lists
        .iter()
        .find(|list| list.name == name)
        .unwrap_or_else(|| panic!("no list {name} in {}", space.key))
}

fn view_names(views: &[View]) -> Vec<&str> {
    views.iter().map(|view| view.name.as_str()).collect()
}

fn view_positions(views: &[View]) -> Vec<i64> {
    views.iter().map(|view| view.position).collect()
}

fn defaults_of(columns: &[&str]) -> Vec<String> {
    columns.iter().map(|c| c.to_string()).collect()
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 28).unwrap()
}

/// A database with two cached projects and no tracked Space.
async fn lab() -> (TempDir, Db) {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    execute(
        &db,
        "INSERT INTO cache.space (id, key, name, raw) VALUES
           ('10001', 'NW', 'Website relaunch', '{}'),
           ('10002', 'NWS', 'Northwind support', '{}')",
    )
    .await;
    (dir, db)
}

/// A database whose Website relaunch project is tracked, without versions.
async fn tracked_lab() -> (TempDir, Db) {
    let (dir, db) = lab().await;
    track_project(&db, NW.into(), true).await.unwrap();
    (dir, db)
}

mod defaults_on_tracking {
    use super::*;

    #[tokio::test]
    async fn a_tracked_project_gets_a_space_with_three_views_grouped_by_status() {
        let (_dir, db) = tracked_lab().await;

        let space = space_node_id(&db, NW).await;

        let views = views_of(&db, space).await.unwrap();
        assert_eq!(view_names(&views), ["All issues", "Board", "Table"]);
        assert_eq!(
            views.iter().map(|v| v.layout).collect::<Vec<_>>(),
            [Layout::List, Layout::Board, Layout::Table]
        );
        assert!(views.iter().all(|v| v.group_by == GroupBy::Status));
        assert!(
            views
                .iter()
                .all(|v| v.columns == defaults_of(&DEFAULT_COLUMNS))
        );
        assert_eq!(
            views.iter().map(|v| v.is_default).collect::<Vec<_>>(),
            [true, false, false]
        );
        assert_dense(&view_positions(&views));
    }

    #[tokio::test]
    async fn without_cached_versions_there_are_three_lists_each_with_one_list_view() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;

        let lists = children(&db, space).await;

        assert_eq!(names(&lists), ["Current sprint", "Epics", "Open bugs"]);
        assert_dense(&positions(&lists));
        for (name, _) in &lists {
            let views = views_of(&db, list_id(&db, name).await).await.unwrap();
            assert_eq!(view_names(&views), [LIST_VIEW], "{name}");
            assert_eq!(views[0].layout, Layout::List, "{name}");
            assert_eq!(views[0].group_by, GroupBy::Status, "{name}");
        }
    }

    #[tokio::test]
    async fn the_release_list_names_the_unreleased_version_due_first() {
        let dir = temp_config_dir();
        let db = Db::open(dir.path()).unwrap();
        execute(
            &db,
            "INSERT INTO cache.space (id, key, name, raw) VALUES ('10001', 'NW', 'Website relaunch', '{}');
             INSERT INTO cache.version (id, project_id, name, release_date, released) VALUES
               ('20001', '10001', '2.3.1', '2026-09-01', 1),
               ('20002', '10001', '2.5.0', '2026-12-01', 0),
               ('20003', '10001', '2.4.0', '2026-11-15', 0),
               ('20004', '10001', '3.0.0', NULL, 0)",
        )
        .await;
        track_project(&db, NW.into(), true).await.unwrap();

        let lists = children(&db, space_node_id(&db, NW).await).await;

        assert_eq!(
            names(&lists),
            ["Current sprint", "Epics", "Release 2.4.0", "Open bugs"]
        );
        let stored: serde_json::Value = serde_json::from_str(
            &text(
                &db,
                "SELECT filter FROM filter_list WHERE name = 'Release 2.4.0'",
            )
            .await,
        )
        .unwrap();
        assert_eq!(
            stored,
            json!({ "conditions": [{ "field": "release", "op": "is", "value": "20003" }] })
        );
    }

    #[tokio::test]
    async fn the_default_lists_store_their_conditions() {
        let (_dir, db) = tracked_lab().await;

        let stored = |name: &'static str| {
            let db = db.clone();
            async move {
                let json = text(
                    &db,
                    format!("SELECT filter FROM filter_list WHERE name = '{name}'"),
                )
                .await;
                serde_json::from_str::<serde_json::Value>(&json).unwrap()
            }
        };

        assert_eq!(
            stored("Current sprint").await,
            json!({ "conditions": [{ "field": "sprint", "op": "is", "value": "active" }] })
        );
        assert_eq!(
            stored("Epics").await,
            json!({ "conditions": [{ "field": "type", "op": "is", "value": "Epic" }] })
        );
        assert_eq!(
            stored("Open bugs").await,
            json!({ "conditions": [
                { "field": "type", "op": "is", "value": "Bug" },
                { "field": "statusCategory", "op": "isNot", "value": "done" },
            ] })
        );
    }

    #[tokio::test]
    async fn tracking_again_after_untracking_creates_nothing_twice() {
        let (_dir, db) = tracked_lab().await;
        let nodes = number(&db, "SELECT COUNT(*) FROM filter_list").await;
        let views = number(&db, "SELECT COUNT(*) FROM view").await;

        track_project(&db, NW.into(), false).await.unwrap();
        track_project(&db, NW.into(), true).await.unwrap();
        track_project(&db, NW.into(), true).await.unwrap();

        assert_eq!(number(&db, "SELECT COUNT(*) FROM filter_list").await, nodes);
        assert_eq!(number(&db, "SELECT COUNT(*) FROM view").await, views);
    }

    #[tokio::test]
    async fn an_untracked_space_leaves_the_tree_and_comes_back_with_its_lists() {
        let (_dir, db) = tracked_lab().await;
        track_project(&db, NWS.into(), true).await.unwrap();

        track_project(&db, NW.into(), false).await.unwrap();
        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        assert_eq!(
            tree.spaces
                .iter()
                .map(|s| s.key.as_str())
                .collect::<Vec<_>>(),
            ["NWS"]
        );

        track_project(&db, NW.into(), true).await.unwrap();
        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        let nw = find_space(&tree, "NW");
        assert_eq!(
            nw.lists.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(),
            ["Current sprint", "Epics", "Open bugs"]
        );
    }

    #[tokio::test]
    async fn tracking_a_project_never_marked_as_tracked_makes_no_space_node() {
        let (_dir, db) = lab().await;

        track_project(&db, NWS.into(), false).await.unwrap();

        assert_eq!(
            number(&db, "SELECT COUNT(*) FROM filter_list WHERE kind = 'space'").await,
            0
        );
    }

    #[tokio::test]
    async fn ensure_tracked_spaces_gives_earlier_tracked_spaces_their_defaults_once() {
        let (_dir, db) = lab().await;
        execute(
            &db,
            "INSERT INTO space (project_id, tracked, position) VALUES ('10001', 1, 0), ('10002', 0, 1)",
        )
        .await;

        ensure_tracked_spaces(&db).await.unwrap();
        let lists = children(&db, space_node_id(&db, NW).await).await;
        let nodes = number(&db, "SELECT COUNT(*) FROM filter_list").await;
        ensure_tracked_spaces(&db).await.unwrap();

        assert_eq!(names(&lists), ["Current sprint", "Epics", "Open bugs"]);
        assert_eq!(number(&db, "SELECT COUNT(*) FROM filter_list").await, nodes);
        assert_eq!(
            number(&db, "SELECT COUNT(*) FROM filter_list WHERE kind = 'space'").await,
            1
        );
    }
}

mod the_seeded_levels {
    use super::*;

    #[tokio::test]
    async fn everything_and_the_home_lists_start_with_one_all_issues_view() {
        let (_dir, db) = lab().await;

        for (kind, group) in [
            ("everything", GroupBy::Project),
            ("pinned", GroupBy::None),
            ("viewed", GroupBy::None),
        ] {
            let views = views_of(&db, node_id(&db, kind).await).await.unwrap();

            assert_eq!(view_names(&views), ["All issues"], "{kind}");
            assert_eq!(views[0].layout, Layout::List, "{kind}");
            assert_eq!(views[0].group_by, group, "{kind}");
            assert!(views[0].is_default, "{kind}");
        }
    }

    #[tokio::test]
    async fn home_holds_bookmarks_with_its_active_pins_and_no_unread_list() {
        let (_dir, db) = lab().await;

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        let home: Vec<(Kind, &str, Option<i64>)> = tree
            .home
            .iter()
            .map(|n| (n.kind, n.name.as_str(), n.count))
            .collect();
        assert_eq!(
            home,
            [
                (Kind::Viewed, "Recently viewed", Some(0)),
                (Kind::Pinned, "Bookmarks", Some(0)),
            ]
        );
        assert!(tree.pinned_lists.is_empty());
        assert_eq!(tree.everything.kind, Kind::Everything);
        assert_eq!(tree.everything.count, Some(0));
        assert!(tree.spaces.is_empty());
    }

    #[tokio::test]
    async fn a_list_whose_stored_filter_is_broken_shows_an_error_and_no_count() {
        let (_dir, db) = tracked_lab().await;
        execute(
            &db,
            "UPDATE filter_list SET filter = 'not json' WHERE name = 'Epics'",
        )
        .await;

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        let nw = find_space(&tree, "NW");
        let epics = find_list(nw, "Epics");
        assert_eq!(epics.count, None);
        assert!(epics.error.is_some());
        let sprint = find_list(nw, "Current sprint");
        assert_eq!((sprint.count, sprint.error.clone()), (Some(0), None));
        assert_eq!(nw.count, 0);
    }

    #[tokio::test]
    async fn every_list_node_carries_its_own_conditions_and_a_description() {
        let (_dir, db) = tracked_lab().await;

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        let nw = find_space(&tree, "NW");
        let bugs = find_list(nw, "Open bugs");
        assert_eq!(bugs.own_conditions, 2);
        assert!(!bugs.description.is_empty());
        let epics = find_list(nw, "Epics");
        assert_eq!(epics.own_conditions, 1);
        assert!(!epics.description.is_empty());
        assert_eq!(tree.everything.own_conditions, 0);
    }
}

mod the_tree_on_the_demo_site {
    use super::*;

    struct Synced {
        _fake: FakeJira,
        _dir: TempDir,
        ctx: SyncContext,
    }

    impl Synced {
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
            let synced = Self {
                _fake: fake,
                _dir: dir,
                ctx,
            };
            synced.sync().await;
            synced
        }

        async fn sync(&self) {
            let emit: Emit = Arc::new(|_| {});
            full_sync(&self.ctx, &*emit).await.unwrap();
        }

        fn db(&self) -> &Db {
            &self.ctx.db
        }

        async fn tree(&self) -> SidebarTree {
            sidebar_tree(self.db(), viewer(Some(ME_ACCOUNT_ID)))
                .await
                .unwrap()
        }
    }

    #[tokio::test]
    async fn spaces_count_every_issue_they_hold_done_included_and_everything_sums_them() {
        let site = Synced::new().await;

        let tree = site.tree().await;

        let mut held = Vec::new();
        for space in &tree.spaces {
            held.push(
                number(
                    site.db(),
                    format!(
                        "SELECT COUNT(*) FROM cache.issue WHERE project_id = '{}' AND gone = 0",
                        space.project_id
                    ),
                )
                .await,
            );
        }
        let counts: Vec<i64> = tree.spaces.iter().map(|s| s.count).collect();
        assert_eq!(counts, held);
        assert!(find_space(&tree, "NW").count > 26);
        assert_eq!(tree.everything.count, Some(held.iter().sum::<i64>()));
        assert_eq!(
            tree.spaces
                .iter()
                .map(|s| s.project_id.as_str())
                .collect::<Vec<_>>(),
            PROJECT_IDS
        );
    }

    #[tokio::test]
    async fn subtasks_count_in_the_sidebar_whatever_their_views_show() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;
        let issues_in_nw = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue WHERE project_id = '10001' AND gone = 0",
        )
        .await;
        let subtasks_in_nw = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue
             WHERE project_id = '10001' AND gone = 0 AND type_is_subtask = 1",
        )
        .await;
        let before = site.tree().await;

        for view in views_of(site.db(), nw).await.unwrap() {
            view_set_subtasks(site.db(), view.id, SubtaskMode::List)
                .await
                .unwrap();
        }

        assert_eq!(subtasks_in_nw, 8);
        assert_eq!(find_space(&before, "NW").count, issues_in_nw);
        assert_eq!(site.tree().await, before);
    }

    #[tokio::test]
    async fn the_website_relaunch_default_lists_count_every_issue_their_filter_returns() {
        let site = Synced::new().await;

        let tree = site.tree().await;

        let nw = find_space(&tree, "NW");
        let names: Vec<&str> = nw.lists.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            ["Current sprint", "Epics", "Release 2.4.0", "Open bugs"]
        );
        let epics = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue
             WHERE project_id = '10001' AND gone = 0 AND issue_type = 'Epic'",
        )
        .await;
        assert_eq!(find_list(nw, "Epics").count, Some(epics));
        assert!(epics >= 5);
        assert!(find_list(nw, "Current sprint").count >= Some(12));
        assert!(find_list(nw, "Release 2.4.0").count >= Some(9));
        assert_eq!(find_list(nw, "Open bugs").count, Some(3));
        assert!(nw.lists.iter().all(|l| l.error.is_none()));
    }

    #[tokio::test]
    async fn the_archive_project_stays_out_of_the_tree() {
        let site = Synced::new().await;

        let tree = site.tree().await;

        assert!(tree.spaces.iter().all(|s| s.key != "ARC"));
        assert_eq!(tree.spaces.len(), 5);
    }

    #[tokio::test]
    async fn a_reviewer_list_counts_the_issues_in_review_waiting_for_me_after_the_next_sync() {
        let site = Synced::new().await;
        let in_review = text(
            site.db(),
            "SELECT id FROM cache.status WHERE name = 'In Review'",
        )
        .await;
        let nw = space_node_id(site.db(), NW).await;

        let created = list_create(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            "Code reviews".into(),
            Some(filter(vec![
                Condition::is(Field::Status, in_review),
                Condition::is(Field::Custom(REVIEWER.into()), "me"),
            ])),
        )
        .await
        .unwrap();
        site.sync().await;

        let tree = site.tree().await;
        let reviews = find_list(find_space(&tree, "NW"), "Code reviews");
        assert_eq!(reviews.id, created);
        assert_eq!(reviews.count, Some(2));
        assert_eq!(reviews.own_conditions, 2);
        assert_eq!(
            number(
                site.db(),
                format!("SELECT in_list FROM field_choice WHERE field_id = '{REVIEWER}'")
            )
            .await,
            1
        );
        assert_eq!(
            number(
                site.db(),
                format!("SELECT in_detail FROM field_choice WHERE field_id = '{REVIEWER}'")
            )
            .await,
            0
        );
    }

    #[tokio::test]
    async fn a_list_never_counts_issues_of_another_project() {
        let site = Synced::new().await;
        let viewer = viewer(Some(ME_ACCOUNT_ID));
        let lum = space_node_id(site.db(), "10003").await;
        let everything = node_id(site.db(), "everything").await;

        list_create(site.db(), viewer.clone(), lum, "Bugs".into(), Some(bugs()))
            .await
            .unwrap();
        list_create(
            site.db(),
            viewer,
            everything,
            "All bugs".into(),
            Some(bugs()),
        )
        .await
        .unwrap();

        let tree = site.tree().await;
        let bugs_in_lum = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue
             WHERE project_id = '10003' AND issue_type = 'Bug' AND gone = 0",
        )
        .await;
        let bugs_in_tracked_projects = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue
             WHERE issue_type = 'Bug' AND gone = 0
               AND project_id IN (SELECT project_id FROM space WHERE tracked = 1)",
        )
        .await;
        assert_eq!(
            find_list(find_space(&tree, "LUM"), "Bugs").count,
            Some(bugs_in_lum)
        );
        let global = tree.home.iter().find(|n| n.name == "All bugs").unwrap();
        assert_eq!(global.count, Some(bugs_in_tracked_projects));
        assert!(global.count > find_list(find_space(&tree, "LUM"), "Bugs").count);
    }

    #[tokio::test]
    async fn the_match_count_of_a_space_is_the_space_and_the_draft() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;
        let tree = site.tree().await;
        let open_bugs = find_list(find_space(&tree, "NW"), "Open bugs")
            .count
            .unwrap();
        let all_bugs = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue WHERE project_id = '10001' AND issue_type = 'Bug'",
        )
        .await;

        let everything_in_the_space = list_match_count(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            Filter::default(),
            false,
        )
        .await
        .unwrap();
        let bugs_in_the_space =
            list_match_count(site.db(), viewer(Some(ME_ACCOUNT_ID)), nw, bugs(), false)
                .await
                .unwrap();

        let in_space = "FROM cache.issue WHERE project_id = '10001' AND gone = 0";
        assert_eq!(
            everything_in_the_space,
            number(site.db(), format!("SELECT COUNT(*) {in_space}")).await
        );
        assert!(everything_in_the_space > 26);
        assert_eq!(bugs_in_the_space, all_bugs);
        assert!(bugs_in_the_space >= open_bugs);
    }

    #[tokio::test]
    async fn the_match_count_of_a_list_replaces_its_own_filter_but_keeps_its_ancestors() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;
        let epics = number(
            site.db(),
            format!("SELECT id FROM filter_list WHERE name = 'Epics' AND parent_id = {nw}"),
        )
        .await;
        let me = viewer(Some(ME_ACCOUNT_ID));

        let from_the_list = list_match_count(site.db(), me.clone(), epics, bugs(), false)
            .await
            .unwrap();
        let from_the_space = list_match_count(site.db(), me, nw, bugs(), false)
            .await
            .unwrap();

        assert_eq!(from_the_list, from_the_space);
    }

    #[tokio::test]
    async fn the_match_count_on_everything_covers_all_tracked_projects() {
        let site = Synced::new().await;
        let everything = node_id(site.db(), "everything").await;

        let count = list_match_count(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            everything,
            Filter::default(),
            false,
        )
        .await
        .unwrap();

        let tracked = "FROM cache.issue WHERE gone = 0
             AND project_id IN (SELECT project_id FROM space WHERE tracked = 1)";
        assert_eq!(
            count,
            number(site.db(), format!("SELECT COUNT(*) {tracked}")).await
        );
    }

    #[tokio::test]
    async fn the_match_count_counts_subtask_type_issues_that_match_the_conditions() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;

        let count = list_match_count(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            filter(vec![Condition::is(Field::Type, "Subtask")]),
            false,
        )
        .await
        .unwrap();

        assert_eq!(count, 8);
    }

    #[tokio::test]
    async fn a_filter_list_for_subtask_type_issues_counts_them_in_the_sidebar() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;

        list_create(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            "Small steps".into(),
            Some(filter(vec![Condition::is(Field::Type, "Subtask")])),
        )
        .await
        .unwrap();

        let tree = site.tree().await;
        let subtasks = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue
             WHERE project_id = '10001' AND issue_type = 'Subtask' AND gone = 0",
        )
        .await;
        assert_eq!(
            find_list(find_space(&tree, "NW"), "Small steps").count,
            Some(subtasks)
        );
        assert_eq!(subtasks, 8);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_match_count_with_me_counts_only_issues_assigned_to_the_connected_account() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;

        let everyone = list_match_count(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            Filter::default(),
            false,
        )
        .await
        .unwrap();
        let mine = list_match_count(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            Filter::default(),
            true,
        )
        .await
        .unwrap();

        let assigned_to_me = format!(
            "FROM cache.issue WHERE project_id = '10001' AND gone = 0
             AND assignee_id = '{ME_ACCOUNT_ID}'"
        );
        assert_eq!(
            mine,
            number(site.db(), format!("SELECT COUNT(*) {assigned_to_me}")).await
        );
        assert!(mine > 0);
        assert!(mine < everyone);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_match_count_with_me_agrees_with_the_top_level_rows_of_the_narrowed_view() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;
        let view = views_of(site.db(), nw).await.unwrap()[0].id;
        view_set_subtasks(site.db(), view, SubtaskMode::Hidden)
            .await
            .unwrap();

        let mine = list_match_count(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            Filter::default(),
            true,
        )
        .await
        .unwrap();
        let data = view_rows(
            site.db(),
            viewer(Some(ME_ACCOUNT_ID)),
            nw,
            view,
            Narrowing {
                me: true,
                ..Narrowing::default()
            },
        )
        .await
        .unwrap();

        assert_eq!(data.rows.len() as i64, mine);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_match_count_with_me_and_no_connected_account_is_zero() {
        let site = Synced::new().await;
        let nw = space_node_id(site.db(), NW).await;

        let count = list_match_count(site.db(), viewer(None), nw, Filter::default(), true)
            .await
            .unwrap();

        assert_eq!(count, 0);
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_filter_fields_are_the_standard_ones_then_the_opted_in_custom_fields() {
        let site = Synced::new().await;
        let everything = node_id(site.db(), "everything").await;
        let before = filter_options(site.db(), everything).await.unwrap();
        assert!(
            before
                .fields
                .iter()
                .all(|f| !f.id.starts_with("customfield_"))
        );
        for id in [REVIEWER, "customfield_10016"] {
            taskboard_lib::field_choice::field_choice_set(site.db(), id.into(), true, true)
                .await
                .unwrap();
        }

        let options = filter_options(site.db(), everything).await.unwrap();

        let ids: Vec<&str> = options.fields.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(
            ids[..19],
            [
                "status",
                "statusCategory",
                "type",
                "assignee",
                "reporter",
                "priority",
                "epic",
                "issueKey",
                "parentKey",
                "release",
                "sprint",
                "labels",
                "due",
                "updated",
                "created",
                "lastView",
                "lastInteraction",
                "project",
                "text",
            ]
        );
        let kind_of = |id: &str| options.fields.iter().find(|f| f.id == id).map(|f| f.kind);
        for id in ["updated", "created", "lastView", "lastInteraction"] {
            assert_eq!(kind_of(id), Some(ValueKind::Timestamp), "{id}");
        }
        assert_eq!(kind_of("text"), Some(ValueKind::Search));
        for (id, name, kind) in [
            ("issueKey", "Issue ID", ValueKind::IssueKeys),
            ("parentKey", "Parent ID", ValueKind::ParentKeys),
        ] {
            let field = options.fields.iter().find(|f| f.id == id).unwrap();
            assert_eq!(field.kind, kind, "{id}");
            assert_eq!(field.name, name, "{id}");
        }
        assert_eq!(
            options
                .fields
                .iter()
                .find(|f| f.id == "text")
                .map(|f| f.name.as_str()),
            Some("Text")
        );
        assert_eq!(kind_of(REVIEWER), Some(ValueKind::User));
        assert_eq!(kind_of("customfield_10016"), Some(ValueKind::Number));
        for left_out in [
            "customfield_10020",
            "customfield_10017",
            "customfield_10019",
        ] {
            assert_eq!(kind_of(left_out), None, "{left_out}");
        }
    }

    #[tokio::test]
    #[ignore = "syncs the demo site into a temp database"]
    async fn the_filter_choices_come_from_the_cache_in_a_useful_order() {
        let site = Synced::new().await;
        let everything = node_id(site.db(), "everything").await;

        let options = filter_options(site.db(), everything).await.unwrap();

        assert!(!options.statuses.is_empty());
        let priorities: Vec<&str> = options.priorities.iter().map(|c| c.name.as_str()).collect();
        let rank = |name: &str| priorities.iter().position(|p| *p == name);
        for (higher, lower) in [("Highest", "High"), ("High", "Medium"), ("Medium", "Low")] {
            if let (Some(a), Some(b)) = (rank(higher), rank(lower)) {
                assert!(a < b, "{higher} before {lower}: {priorities:?}");
            }
        }
        let sprint_ids: Vec<&str> = options.sprints.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(sprint_ids[..3], ["active", "future", "closed"]);
        let tracked_epics = number(
            site.db(),
            "SELECT COUNT(*) FROM cache.issue
             WHERE is_epic = 1 AND gone = 0 AND project_id IN (SELECT project_id FROM space WHERE tracked = 1)",
        )
        .await;
        assert_eq!(options.epics.len() as i64, tracked_epics);
        let checkout_key = text(
            site.db(),
            "SELECT key FROM cache.issue WHERE is_epic = 1 AND summary = 'Checkout' AND key LIKE 'NW-%'",
        )
        .await;
        assert!(
            options
                .epics
                .iter()
                .any(|c| c.name == format!("{checkout_key} · Checkout"))
        );
        assert!(options.releases.iter().any(|c| c.name == "NW · 2.4.0"));
        let mut labels: Vec<&str> = options.labels.iter().map(|c| c.id.as_str()).collect();
        let total = labels.len();
        labels.sort();
        labels.dedup();
        assert_eq!(labels.len(), total);
    }
}

mod filter_status_choices {
    use super::*;

    #[tokio::test]
    async fn only_statuses_of_tracked_projects_issues_are_offered() {
        let (_dir, db) = tracked_lab().await;
        execute(
            &db,
            "INSERT INTO cache.status (id, name, category) VALUES
               ('s1', 'To Do', 'new'), ('s2', 'Done', 'done'),
               ('s3', 'Archived', 'done'), ('s4', 'Unused', 'new');
             INSERT INTO cache.issue (id, key, project_id, summary, issue_type, status_id,
               status_category, created_at, updated_at, synced_at) VALUES
               ('1', 'NW-1', '10001', 'One', 'Task', 's1', 'new', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('2', 'NW-2', '10001', 'Two', 'Task', 's2', 'done', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('3', 'NWS-1', '10002', 'Three', 'Task', 's3', 'done', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z')",
        )
        .await;

        let options = filter_options(&db, node_id(&db, "everything").await)
            .await
            .unwrap();

        let statuses: Vec<(&str, &str)> = options
            .statuses
            .iter()
            .map(|c| (c.id.as_str(), c.name.as_str()))
            .collect();
        assert_eq!(statuses, [("s2", "Done"), ("s1", "To Do")]);
    }
}

mod filter_value_choices_per_level {
    use super::*;
    use taskboard_lib::lists::FilterOptions;

    /// Two tracked Spaces whose issues use different statuses, types, priorities, releases and epics.
    /// NW-1 sits under the support epic NWS-5; NWS-6 parents nothing.
    async fn two_spaces() -> (TempDir, Db) {
        let (dir, db) = tracked_lab().await;
        track_project(&db, NWS.into(), true).await.unwrap();
        execute(
            &db,
            "INSERT INTO cache.status (id, name, category) VALUES
               ('s1', 'To Do', 'new'), ('s2', 'Done', 'done'), ('s3', 'Archived', 'done');
             INSERT INTO cache.version (id, project_id, name, release_date, released) VALUES
               ('v1', '10001', '2.4.0', '2026-11-15', 0), ('v2', '10002', '1.0.0', '2026-11-20', 0);
             INSERT INTO cache.issue (id, key, project_id, summary, issue_type, is_epic, parent_id,
               status_id, status_category, priority, created_at, updated_at, synced_at) VALUES
               ('1', 'NW-1', '10001', 'Pick the colors', 'Task', 0, '5', 's1', 'new', 'High',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('2', 'NW-2', '10001', 'Fix the footer', 'Bug', 0, NULL, 's2', 'done', 'Medium',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('3', 'NW-3', '10001', 'Checkout', 'Epic', 1, NULL, 's1', 'new', NULL,
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('4', 'NWS-1', '10002', 'Reset a password', 'Story', 0, NULL, 's3', 'done', 'Lowest',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('5', 'NWS-5', '10002', 'Support portal', 'Epic', 1, NULL, 's3', 'done', NULL,
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('6', 'NWS-6', '10002', 'Unrelated epic', 'Epic', 1, NULL, 's3', 'done', NULL,
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z')",
        )
        .await;
        (dir, db)
    }

    fn names(choices: &[taskboard_lib::lists::Choice]) -> Vec<&str> {
        choices.iter().map(|c| c.name.as_str()).collect()
    }

    /// Statuses, types, priorities, releases and epics, by name.
    fn values(o: &FilterOptions) -> [Vec<&str>; 5] {
        [
            names(&o.statuses),
            names(&o.types),
            names(&o.priorities),
            names(&o.releases),
            names(&o.epics),
        ]
    }

    #[tokio::test]
    async fn a_space_offers_only_the_values_its_own_issues_and_versions_use() {
        let (_dir, db) = two_spaces().await;

        let nw = filter_options(&db, space_node_id(&db, NW).await)
            .await
            .unwrap();
        let nws = filter_options(&db, space_node_id(&db, NWS).await)
            .await
            .unwrap();

        assert_eq!(
            values(&nw),
            [
                vec!["Done", "To Do"],
                vec!["Bug", "Epic", "Task"],
                vec!["High", "Medium"],
                vec!["NW · 2.4.0"],
                vec!["NW-3 · Checkout", "NWS-5 · Support portal"],
            ]
        );
        assert_eq!(
            values(&nws),
            [
                vec!["Archived"],
                vec!["Epic", "Story"],
                vec!["Lowest"],
                vec!["NWS · 1.0.0"],
                vec!["NWS-5 · Support portal", "NWS-6 · Unrelated epic"],
            ]
        );
    }

    #[tokio::test]
    async fn a_filter_list_under_a_space_is_scoped_like_its_space() {
        let (_dir, db) = two_spaces().await;
        let space = space_node_id(&db, NW).await;
        let list = list_create(&db, viewer(None), space, "Bugs".into(), Some(bugs()))
            .await
            .unwrap();

        let in_space = filter_options(&db, space).await.unwrap();
        let in_list = filter_options(&db, list).await.unwrap();

        assert_eq!(values(&in_list), values(&in_space));
        assert!(!names(&in_list.statuses).contains(&"Archived"));
    }

    #[tokio::test]
    async fn everything_offers_the_values_of_every_tracked_space() {
        let (_dir, db) = two_spaces().await;

        let options = filter_options(&db, node_id(&db, "everything").await)
            .await
            .unwrap();

        assert_eq!(
            values(&options),
            [
                vec!["Archived", "Done", "To Do"],
                vec!["Bug", "Epic", "Story", "Task"],
                vec!["High", "Medium", "Lowest"],
                vec!["NW · 2.4.0", "NWS · 1.0.0"],
                vec![
                    "NW-3 · Checkout",
                    "NWS-5 · Support portal",
                    "NWS-6 · Unrelated epic"
                ],
            ]
        );
    }

    #[tokio::test]
    async fn an_epic_of_another_project_is_offered_only_when_it_parents_one_of_the_spaces_issues() {
        let (_dir, db) = two_spaces().await;
        let nw = space_node_id(&db, NW).await;

        let options = filter_options(&db, nw).await.unwrap();

        let epics = names(&options.epics);
        assert!(epics.contains(&"NWS-5 · Support portal"));
        assert!(!epics.contains(&"NWS-6 · Unrelated epic"));
    }
}

mod filter_fields_per_level {
    use super::*;
    use taskboard_lib::space_config::{FieldVisibility, space_set_field};

    const ZONE: &str = "customfield_10001";
    const BETA: &str = "customfield_10003";

    async fn two_spaces() -> (TempDir, Db) {
        let (dir, db) = tracked_lab().await;
        track_project(&db, NWS.into(), true).await.unwrap();
        execute(
            &db,
            "INSERT INTO cache.field (id, name, type) VALUES
               ('customfield_10001', 'Zone', 'string'),
               ('customfield_10003', 'Beta', 'string')",
        )
        .await;
        for id in [ZONE, BETA] {
            taskboard_lib::field_choice::field_choice_set(&db, id.into(), true, true)
                .await
                .unwrap();
        }
        (dir, db)
    }

    async fn hide(db: &Db, project: &str, field: &str, visibility: FieldVisibility) {
        space_set_field(db, project.into(), field.into(), visibility)
            .await
            .unwrap();
    }

    /// The custom fields offered, then the custom fields kept out.
    async fn custom_fields(db: &Db, level: i64) -> (Vec<String>, Vec<String>) {
        let options = filter_options(db, level).await.unwrap();
        let custom = |fields: Vec<taskboard_lib::lists::FilterField>| {
            fields
                .into_iter()
                .map(|f| f.id)
                .filter(|id| id.starts_with("customfield_"))
                .collect::<Vec<_>>()
        };
        (custom(options.fields), custom(options.hidden_fields))
    }

    #[tokio::test]
    async fn a_field_hidden_in_lists_or_everywhere_moves_to_the_hidden_fields_of_that_space_and_its_lists()
     {
        for visibility in [FieldVisibility::HiddenInList, FieldVisibility::Hidden] {
            let (_dir, db) = two_spaces().await;
            let space = space_node_id(&db, NW).await;
            let list = list_create(&db, viewer(None), space, "Bugs".into(), Some(bugs()))
                .await
                .unwrap();
            let other_space = space_node_id(&db, NWS).await;
            hide(&db, NW, ZONE, visibility).await;

            for level in [space, list] {
                assert_eq!(
                    custom_fields(&db, level).await,
                    (vec![BETA.to_string()], vec![ZONE.to_string()]),
                    "{visibility:?} on {level}"
                );
            }
            assert_eq!(
                custom_fields(&db, other_space).await,
                (vec![BETA.to_string(), ZONE.to_string()], vec![]),
                "{visibility:?} elsewhere"
            );
        }
    }

    #[tokio::test]
    async fn a_field_not_opted_in_for_the_list_is_never_offered_but_one_in_use_stays_listed_as_hidden()
     {
        let (_dir, db) = two_spaces().await;
        let space = space_node_id(&db, NW).await;
        let everything = node_id(&db, "everything").await;
        taskboard_lib::field_choice::field_choice_set(&db, ZONE.into(), false, true)
            .await
            .unwrap();
        assert_eq!(
            custom_fields(&db, space).await,
            (vec![BETA.to_string()], vec![ZONE.to_string()])
        );

        taskboard_lib::field_choice::field_choice_set(&db, ZONE.into(), false, false)
            .await
            .unwrap();
        assert_eq!(
            custom_fields(&db, space).await,
            (vec![BETA.to_string()], vec![])
        );

        execute(
            &db,
            r#"INSERT INTO filter_list (kind, name, filter) VALUES
                 ('list', 'Zone work', '{"conditions":[{"field":"customfield_10001","op":"is","value":"North"}]}')"#,
        )
        .await;

        for level in [space, everything] {
            assert_eq!(
                custom_fields(&db, level).await,
                (vec![BETA.to_string()], vec![ZONE.to_string()]),
                "level {level}"
            );
        }
    }

    #[tokio::test]
    async fn a_field_hidden_only_in_the_detail_is_still_offered() {
        let (_dir, db) = two_spaces().await;
        let space = space_node_id(&db, NW).await;
        hide(&db, NW, ZONE, FieldVisibility::HiddenInDetail).await;

        assert_eq!(
            custom_fields(&db, space).await,
            (vec![BETA.to_string(), ZONE.to_string()], vec![])
        );
    }

    #[tokio::test]
    async fn everything_offers_a_field_unless_every_tracked_space_hides_it() {
        let (_dir, db) = two_spaces().await;
        let everything = node_id(&db, "everything").await;

        hide(&db, NW, ZONE, FieldVisibility::Hidden).await;
        assert_eq!(
            custom_fields(&db, everything).await,
            (vec![BETA.to_string(), ZONE.to_string()], vec![])
        );

        hide(&db, NWS, ZONE, FieldVisibility::HiddenInList).await;
        assert_eq!(
            custom_fields(&db, everything).await,
            (vec![BETA.to_string()], vec![ZONE.to_string()])
        );
    }
}

mod status_category_follows_the_spaces_status_types {
    use super::*;
    use taskboard_lib::status_style::{Style, status_style_set, status_style_set_app};

    const REVIEW: &str = "s1";
    const SHIPPED: &str = "s3";

    /// Two tracked Spaces whose issues share statuses: Review queue (Jira: in progress, NW-1 and NWS-1),
    /// Waiting (to do, NW-2 and NWS-2) and Shipped (done, NW-3 and NWS-3).
    async fn two_spaces() -> (TempDir, Db) {
        let (dir, db) = tracked_lab().await;
        track_project(&db, NWS.into(), true).await.unwrap();
        execute(
            &db,
            "INSERT INTO cache.status (id, name, category) VALUES
               ('s1', 'Review queue', 'indeterminate'), ('s2', 'Waiting', 'new'), ('s3', 'Shipped', 'done');
             INSERT INTO cache.issue (id, key, project_id, summary, issue_type, status_id,
               status_category, created_at, updated_at, synced_at) VALUES
               ('1', 'NW-1', '10001', 'One', 'Task', 's1', 'indeterminate', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('2', 'NW-2', '10001', 'Two', 'Task', 's2', 'new', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('3', 'NW-3', '10001', 'Three', 'Task', 's3', 'done', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('4', 'NWS-1', '10002', 'Four', 'Task', 's1', 'indeterminate', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('5', 'NWS-2', '10002', 'Five', 'Task', 's2', 'new', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
               ('6', 'NWS-3', '10002', 'Six', 'Task', 's3', 'done', '2026-10-20T09:00:00.000Z',
                '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z')",
        )
        .await;
        (dir, db)
    }

    async fn style(db: &Db, project: &str, status: &str, style: Style) {
        status_style_set(db, project.into(), status.into(), Some(style))
            .await
            .unwrap();
    }

    async fn matching(db: &Db, op: Op, category: &str) -> i64 {
        let everything = node_id(db, "everything").await;
        let draft = filter(vec![Condition::new(
            Field::StatusCategory,
            op,
            Some(Value::One(category.into())),
        )]);
        list_match_count(db, viewer(None), everything, draft, false)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn without_an_owner_choice_jiras_category_applies() {
        let (_dir, db) = two_spaces().await;

        assert_eq!(matching(&db, Op::Is, "done").await, 2);
        assert_eq!(matching(&db, Op::Is, "indeterminate").await, 2);
        assert_eq!(matching(&db, Op::IsNot, "done").await, 4);
    }

    #[tokio::test]
    async fn a_status_set_to_done_in_a_space_is_done_there_but_not_in_other_spaces() {
        let (_dir, db) = two_spaces().await;
        style(&db, NW, REVIEW, Style::Done).await;

        assert_eq!(matching(&db, Op::IsNot, "done").await, 3);
        assert_eq!(matching(&db, Op::Is, "done").await, 3);
        assert_eq!(matching(&db, Op::Is, "indeterminate").await, 1);
    }

    #[tokio::test]
    async fn a_status_set_to_to_do_in_a_space_is_new_there_and_keeps_jiras_category_elsewhere() {
        let (_dir, db) = two_spaces().await;
        style(&db, NW, SHIPPED, Style::Todo).await;

        assert_eq!(matching(&db, Op::Is, "new").await, 3);
        assert_eq!(matching(&db, Op::Is, "done").await, 1);
    }

    #[tokio::test]
    async fn a_status_set_to_done_app_wide_is_done_in_every_space() {
        let (_dir, db) = two_spaces().await;
        status_style_set_app(&db, REVIEW.into(), Some(Style::Done))
            .await
            .unwrap();

        assert_eq!(matching(&db, Op::Is, "done").await, 4);
        assert_eq!(matching(&db, Op::Is, "indeterminate").await, 0);
    }

    #[tokio::test]
    async fn a_space_choice_overrides_the_app_wide_style_for_that_space_only() {
        let (_dir, db) = two_spaces().await;
        status_style_set_app(&db, REVIEW.into(), Some(Style::Done))
            .await
            .unwrap();
        style(&db, NW, REVIEW, Style::Progress).await;

        assert_eq!(matching(&db, Op::Is, "indeterminate").await, 1);
        assert_eq!(matching(&db, Op::Is, "done").await, 3);
    }

    #[tokio::test]
    async fn the_sidebar_counts_issues_in_a_status_set_to_done_app_wide() {
        let (_dir, db) = two_spaces().await;
        status_style_set_app(&db, REVIEW.into(), Some(Style::Done))
            .await
            .unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        assert_eq!(find_space(&tree, "NW").count, 3);
        assert_eq!(find_space(&tree, "NWS").count, 3);
        assert_eq!(tree.everything.count, Some(6));

        style(&db, NW, REVIEW, Style::Progress).await;
        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        assert_eq!(find_space(&tree, "NW").count, 3);
        assert_eq!(find_space(&tree, "NWS").count, 3);
    }

    #[tokio::test]
    async fn progress_review_and_blocked_count_as_in_progress() {
        for style_name in [Style::Progress, Style::Review, Style::Blocked] {
            let (_dir, db) = two_spaces().await;
            style(&db, NW, "s2", style_name).await;

            assert_eq!(
                matching(&db, Op::Is, "indeterminate").await,
                3,
                "{style_name:?}"
            );
        }
    }

    #[tokio::test]
    async fn the_sidebar_counts_issues_in_a_status_the_space_set_to_done() {
        let (_dir, db) = two_spaces().await;
        let before = sidebar_tree(&db, viewer(None)).await.unwrap();
        style(&db, NW, REVIEW, Style::Done).await;

        let after = sidebar_tree(&db, viewer(None)).await.unwrap();

        assert_eq!(find_space(&before, "NW").count, 3);
        assert_eq!(find_space(&after, "NW").count, 3);
        assert_eq!(find_space(&after, "NWS").count, 3);
        assert_eq!(before.everything.count, Some(6));
        assert_eq!(after.everything.count, Some(6));
    }
}

mod the_conditions_a_level_shows {
    use super::*;

    fn locked(source: &str) -> LockedCondition {
        LockedCondition {
            field: "Project".into(),
            op: "=".into(),
            value: "NW".into(),
            source: source.into(),
        }
    }

    #[tokio::test]
    async fn everything_has_no_locked_and_no_own_conditions() {
        let (_dir, db) = tracked_lab().await;

        let shown = list_conditions(&db, node_id(&db, "everything").await, None)
            .await
            .unwrap();

        assert_eq!(
            shown,
            ListConditions {
                kind: Kind::Everything,
                locked: vec![],
                own: vec![],
                fixed: None,
                error: None,
                project_fixed: false,
                view: vec![],
                view_error: None,
            }
        );
    }

    #[tokio::test]
    async fn a_space_locks_its_project_and_has_no_own_conditions() {
        let (_dir, db) = tracked_lab().await;

        let shown = list_conditions(&db, space_node_id(&db, NW).await, None)
            .await
            .unwrap();

        assert_eq!(
            shown,
            ListConditions {
                kind: Kind::Space,
                locked: vec![locked("this Space")],
                own: vec![],
                fixed: None,
                error: None,
                project_fixed: false,
                view: vec![],
                view_error: None,
            }
        );
    }

    #[tokio::test]
    async fn a_list_in_a_space_has_a_fixed_project() {
        let (_dir, db) = tracked_lab().await;

        let shown = list_conditions(&db, list_id(&db, "Open bugs").await, None)
            .await
            .unwrap();

        assert!(shown.project_fixed);
    }

    #[tokio::test]
    async fn a_global_list_under_everything_leaves_the_project_free() {
        let (_dir, db) = tracked_lab().await;
        let everything = node_id(&db, "everything").await;
        list_create(&db, viewer(None), everything, "My bugs".into(), None)
            .await
            .unwrap();

        let shown = list_conditions(&db, list_id(&db, "My bugs").await, None)
            .await
            .unwrap();

        assert_eq!(shown.kind, Kind::List);
        assert!(!shown.project_fixed);
    }

    #[tokio::test]
    async fn the_home_lists_leave_the_project_free() {
        let (_dir, db) = tracked_lab().await;

        for kind in ["pinned", "viewed"] {
            let shown = list_conditions(&db, node_id(&db, kind).await, None)
                .await
                .unwrap();

            assert!(!shown.project_fixed, "{kind}");
        }
    }

    #[test]
    fn the_fixed_project_flag_is_sent_as_project_fixed() {
        let shown = ListConditions {
            kind: Kind::List,
            locked: vec![],
            own: vec![],
            fixed: None,
            error: None,
            project_fixed: true,
            view: vec![],
            view_error: None,
        };

        assert_eq!(
            serde_json::to_value(&shown).unwrap()["projectFixed"],
            serde_json::json!(true)
        );
    }

    #[tokio::test]
    async fn a_list_in_a_space_locks_the_spaces_project_and_keeps_its_stored_conditions_as_own() {
        let (_dir, db) = tracked_lab().await;
        let open_bugs = list_id(&db, "Open bugs").await;
        let stored = text(
            &db,
            format!("SELECT filter FROM filter_list WHERE id = {open_bugs}"),
        )
        .await;

        let shown = list_conditions(&db, open_bugs, None).await.unwrap();

        assert_eq!(shown.kind, Kind::List);
        assert_eq!(shown.locked, [locked("from Space")]);
        assert_eq!(shown.own, Filter::parse(Some(&stored)).unwrap().conditions);
        assert_eq!(shown.own.len(), 2);
        assert_eq!(shown.error, None);
    }

    #[tokio::test]
    async fn a_list_whose_stored_filter_is_broken_reports_an_error() {
        let (_dir, db) = tracked_lab().await;
        execute(
            &db,
            "UPDATE filter_list SET filter = 'not json' WHERE name = 'Epics'",
        )
        .await;

        let shown = list_conditions(&db, list_id(&db, "Epics").await, None)
            .await
            .unwrap();

        assert!(shown.error.is_some());
        assert!(shown.own.is_empty());
    }

    #[tokio::test]
    async fn an_unknown_level_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = list_conditions(&db, 9999, None).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_view_of_another_list_is_not_found() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let bugs_view = views_of(&db, list_id(&db, "Open bugs").await)
            .await
            .unwrap()[0]
            .id;

        let err = list_conditions(&db, epics, Some(bugs_view))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_view_adds_its_own_conditions_and_leaves_the_level_untouched() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_filter(&db, viewer(None), view, bugs())
            .await
            .unwrap();

        let shown = list_conditions(&db, epics, Some(view)).await.unwrap();

        assert_eq!(shown.view, bugs().conditions);
        assert_eq!(shown.view_error, None);
        assert_eq!(
            shown.own,
            list_conditions(&db, epics, None).await.unwrap().own
        );
    }

    #[tokio::test]
    async fn a_view_whose_stored_filter_is_broken_reports_a_view_error_and_no_level_error() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;
        db.write(move |tx, _| {
            tx.execute("UPDATE view SET filter = 'not json' WHERE id = ?1", [view])?;
            Ok(())
        })
        .await
        .unwrap();

        let shown = list_conditions(&db, epics, Some(view)).await.unwrap();

        assert!(shown.view_error.is_some());
        assert!(shown.view.is_empty());
        assert_eq!(shown.error, None);
    }
}

mod recently_viewed {
    use super::*;

    const TWO_HOURS_AGO: &str = "2026-10-28T09:00:00Z";
    const THIRTY_SIX_HOURS_AGO: &str = "2026-10-26T23:00:00Z";

    fn window(op: Op, count: u32) -> Condition {
        Condition::new(Field::LastView, op, Some(Value::Days(count)))
    }

    /// Issues NW-1 (viewed two hours before now),NW-2 (viewed 36 hours before now) and NW-3 (never viewed).
    async fn viewed_lab() -> (TempDir, Db) {
        let (dir, db) = tracked_lab().await;
        let issue = |id: &str, key: &str| {
            format!(
                "('{id}', '{key}', '10001', 'Issue {id}', 'Task', 's1', 'new', '2026-10-20T09:00:00.000Z',
                  '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z')"
            )
        };
        let sql = format!(
            "INSERT INTO cache.status (id, name, category) VALUES ('s1', 'To Do', 'new');
             INSERT INTO cache.issue (id, key, project_id, summary, issue_type, status_id,
               status_category, created_at, updated_at, synced_at) VALUES {}, {}, {}",
            issue("1", "NW-1"),
            issue("2", "NW-2"),
            issue("3", "NW-3")
        );
        db.write(move |tx, _| {
            tx.execute_batch(&sql)?;
            Ok(())
        })
        .await
        .unwrap();
        issue_viewed(&db, "1".into(), TWO_HOURS_AGO.parse().unwrap())
            .await
            .unwrap();
        issue_viewed(&db, "2".into(), THIRTY_SIX_HOURS_AGO.parse().unwrap())
            .await
            .unwrap();
        (dir, db)
    }

    async fn shown_keys(db: &Db) -> Vec<String> {
        let node = node_id(db, "viewed").await;
        let view = views_of(db, node).await.unwrap()[0].id;
        let data = view_rows(db, viewer(None), node, view, Narrowing::default())
            .await
            .unwrap();
        let mut keys: Vec<String> = data.rows.values().map(|row| row.key.clone()).collect();
        keys.sort();
        keys
    }

    #[tokio::test]
    async fn the_page_shows_only_issues_viewed_within_the_last_day() {
        let (_dir, db) = viewed_lab().await;

        assert_eq!(shown_keys(&db).await, ["NW-1"]);
    }

    #[tokio::test]
    async fn a_viewed_subtask_is_a_row_but_an_unviewed_child_of_a_viewed_parent_is_not() {
        let (_dir, db) = viewed_lab().await;
        db.write(|tx, _| {
            tx.execute_batch(
                "INSERT INTO cache.issue (id, key, project_id, summary, issue_type, type_is_subtask,
                   parent_id, status_id, status_category, created_at, updated_at, synced_at) VALUES
                   ('4', 'NW-4', '10001', 'Issue 4', 'Subtask', 1, '1', 's1', 'new',
                    '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
                   ('5', 'NW-5', '10001', 'Issue 5', 'Subtask', 1, '1', 's1', 'new',
                    '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z')",
            )?;
            Ok(())
        })
        .await
        .unwrap();
        issue_viewed(&db, "5".into(), TWO_HOURS_AGO.parse().unwrap())
            .await
            .unwrap();

        assert_eq!(shown_keys(&db).await, ["NW-1", "NW-5"]);
    }

    #[tokio::test]
    async fn the_sidebar_counts_the_open_issues_viewed_within_the_window() {
        let (_dir, db) = viewed_lab().await;

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        assert_eq!(tree.home[0].kind, Kind::Viewed);
        assert_eq!(tree.home[0].count, Some(1));
    }

    #[tokio::test]
    async fn the_sidebar_counts_a_done_issue_viewed_within_the_window() {
        let (_dir, db) = viewed_lab().await;
        db.write(|tx, _| {
            tx.execute_batch(
                "INSERT INTO cache.status (id, name, category) VALUES ('s9', 'Shipped', 'done');
                 INSERT INTO cache.issue (id, key, project_id, summary, issue_type, status_id,
                   status_category, created_at, updated_at, synced_at) VALUES
                   ('6', 'NW-6', '10001', 'Issue 6', 'Task', 's9', 'done',
                    '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z'),
                   ('7', 'NW-7', '10001', 'Issue 7', 'Task', 's9', 'done',
                    '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z', '2026-10-20T09:00:00.000Z')",
            )?;
            Ok(())
        })
        .await
        .unwrap();
        issue_viewed(&db, "6".into(), TWO_HOURS_AGO.parse().unwrap())
            .await
            .unwrap();
        issue_viewed(&db, "7".into(), THIRTY_SIX_HOURS_AGO.parse().unwrap())
            .await
            .unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        assert_eq!(shown_keys(&db).await, ["NW-1", "NW-6"]);
        assert_eq!(tree.home[0].count, Some(2));
    }

    #[tokio::test]
    async fn the_node_comes_first_in_home_ahead_of_bookmarks_and_global_lists() {
        let (_dir, db) = tracked_lab().await;
        let everything = node_id(&db, "everything").await;
        list_create(&db, viewer(None), everything, "My bugs".into(), None)
            .await
            .unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        let kinds: Vec<Kind> = tree.home.iter().map(|n| n.kind).collect();
        assert_eq!(kinds, [Kind::Viewed, Kind::Pinned, Kind::List]);
    }

    #[tokio::test]
    async fn its_condition_is_reported_as_fixed_and_no_other_level_has_one() {
        let (_dir, db) = tracked_lab().await;

        let shown = list_conditions(&db, node_id(&db, "viewed").await, None)
            .await
            .unwrap();

        assert_eq!(
            shown,
            ListConditions {
                kind: Kind::Viewed,
                locked: vec![],
                own: vec![],
                fixed: Some(window(Op::WithinLastHours, 24)),
                error: None,
                project_fixed: false,
                view: vec![],
                view_error: None,
            }
        );
        for id in [
            node_id(&db, "everything").await,
            node_id(&db, "pinned").await,
            space_node_id(&db, NW).await,
            list_id(&db, "Open bugs").await,
        ] {
            let other = list_conditions(&db, id, None).await.unwrap();
            assert_eq!(other.fixed, None, "{id}");
        }
    }

    #[tokio::test]
    async fn the_fixed_condition_is_sent_as_fixed() {
        let (_dir, db) = tracked_lab().await;

        let shown = list_conditions(&db, node_id(&db, "viewed").await, None)
            .await
            .unwrap();

        assert_eq!(
            serde_json::to_value(&shown).unwrap()["fixed"],
            json!({ "field": "lastView", "op": "withinLastHours", "value": 24 })
        );
    }

    #[tokio::test]
    async fn a_longer_window_in_days_shows_older_views_and_is_reported_as_the_fixed_condition() {
        let (_dir, db) = viewed_lab().await;
        let node = node_id(&db, "viewed").await;

        list_set_window(&db, node, Op::WithinLastDays, 2)
            .await
            .unwrap();

        assert_eq!(shown_keys(&db).await, ["NW-1", "NW-2"]);
        let shown = list_conditions(&db, node, None).await.unwrap();
        assert_eq!(shown.fixed, Some(window(Op::WithinLastDays, 2)));
        let stored: serde_json::Value = serde_json::from_str(
            &text(
                &db,
                format!("SELECT filter FROM filter_list WHERE id = {node}"),
            )
            .await,
        )
        .unwrap();
        assert_eq!(
            stored,
            json!({ "conditions": [{ "field": "lastView", "op": "withinLastDays", "value": 2 }] })
        );
    }

    #[tokio::test]
    async fn a_shorter_window_in_hours_drops_views_outside_it() {
        let (_dir, db) = viewed_lab().await;
        let node = node_id(&db, "viewed").await;

        list_set_window(&db, node, Op::WithinLastHours, 12)
            .await
            .unwrap();
        assert_eq!(shown_keys(&db).await, ["NW-1"]);
        list_set_window(&db, node, Op::WithinLastHours, 1)
            .await
            .unwrap();

        assert_eq!(shown_keys(&db).await, Vec::<String>::new());
        let shown = list_conditions(&db, node, None).await.unwrap();
        assert_eq!(shown.fixed, Some(window(Op::WithinLastHours, 1)));
    }

    #[tokio::test]
    async fn only_hours_or_days_of_at_least_one_are_a_window() {
        let (_dir, db) = viewed_lab().await;
        let node = node_id(&db, "viewed").await;
        let before = text(
            &db,
            format!("SELECT filter FROM filter_list WHERE id = {node}"),
        )
        .await;

        for (op, count) in [
            (Op::WithinLastHours, 0),
            (Op::WithinLastDays, 0),
            (Op::WithinNextDays, 3),
            (Op::Is, 3),
            (Op::After, 3),
        ] {
            let err = list_set_window(&db, node, op, count).await.unwrap_err();
            assert_eq!(err.kind(), ErrorKind::InvalidInput, "{op:?} {count}");
        }

        assert_eq!(
            text(
                &db,
                format!("SELECT filter FROM filter_list WHERE id = {node}")
            )
            .await,
            before
        );
    }

    #[tokio::test]
    async fn no_other_level_has_a_window() {
        let (_dir, db) = tracked_lab().await;

        for (label, id) in [
            ("filter list", list_id(&db, "Open bugs").await),
            ("Everything", node_id(&db, "everything").await),
            ("Bookmarks", node_id(&db, "pinned").await),
            ("Space", space_node_id(&db, NW).await),
        ] {
            let err = list_set_window(&db, id, Op::WithinLastDays, 3)
                .await
                .unwrap_err();
            assert_eq!(err.kind(), ErrorKind::InvalidInput, "{label}");
        }
        let unknown = list_set_window(&db, 9999, Op::WithinLastDays, 3)
            .await
            .unwrap_err();
        assert_eq!(unknown.kind(), ErrorKind::NotFound);
        assert_eq!(
            number(
                &db,
                "SELECT COUNT(*) FROM filter_list WHERE filter LIKE '%withinLastDays%'"
            )
            .await,
            0
        );
    }
}

mod editing_filter_lists {
    use super::*;

    async fn nw_lists(db: &Db) -> Vec<(String, i64)> {
        children(db, space_node_id(db, NW).await).await
    }

    #[tokio::test]
    async fn a_new_list_goes_last_in_its_space_with_one_list_view() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;

        let id = list_create(
            &db,
            viewer(None),
            space,
            "  Code reviews ".into(),
            Some(bugs()),
        )
        .await
        .unwrap();

        let lists = nw_lists(&db).await;
        assert_eq!(
            names(&lists),
            ["Current sprint", "Epics", "Open bugs", "Code reviews"]
        );
        assert_dense(&positions(&lists));
        let views = views_of(&db, id).await.unwrap();
        assert_eq!(view_names(&views), [LIST_VIEW]);
    }

    #[tokio::test]
    async fn a_new_list_under_everything_goes_to_the_end_of_home() {
        let (_dir, db) = tracked_lab().await;
        let everything = node_id(&db, "everything").await;

        list_create(&db, viewer(None), everything, "My bugs".into(), None)
            .await
            .unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        assert_eq!(
            tree.home
                .iter()
                .map(|n| n.name.as_str())
                .collect::<Vec<_>>(),
            ["Recently viewed", "Bookmarks", "My bugs"]
        );
        assert_eq!(tree.home[2].kind, Kind::List);
        assert_eq!(
            number(
                &db,
                "SELECT position FROM filter_list WHERE name = 'My bugs'"
            )
            .await,
            1
        );
    }

    #[tokio::test]
    async fn a_list_needs_a_name_and_a_space_or_everything_as_parent() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;
        let epics = list_id(&db, "Epics").await;

        let empty = list_create(&db, viewer(None), space, "   ".into(), None)
            .await
            .unwrap_err();
        let under_a_list = list_create(&db, viewer(None), epics, "Nested".into(), None)
            .await
            .unwrap_err();
        let under_nothing = list_create(&db, viewer(None), 9999, "Lost".into(), None)
            .await
            .unwrap_err();

        assert_eq!(empty.kind(), ErrorKind::InvalidInput);
        assert_eq!(under_a_list.kind(), ErrorKind::InvalidInput);
        assert_eq!(under_nothing.kind(), ErrorKind::NotFound);
        assert_eq!(nw_lists(&db).await.len(), 3);
    }

    #[tokio::test]
    async fn a_list_with_an_unknown_custom_field_is_rejected_and_not_stored() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;

        let err = list_create(
            &db,
            viewer(None),
            space,
            "Ghost".into(),
            Some(filter(vec![Condition::is(
                Field::Custom("customfield_99999".into()),
                "x",
            )])),
        )
        .await
        .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(nw_lists(&db).await.len(), 3);
    }

    #[tokio::test]
    async fn renaming_trims_the_name_and_refuses_an_empty_one() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;

        list_rename(&db, epics, "  Big rocks ".into())
            .await
            .unwrap();
        let err = list_rename(&db, epics, "  ".into()).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(names(&nw_lists(&db).await)[1], "Big rocks");
    }

    #[tokio::test]
    async fn a_duplicate_sits_right_after_the_original_with_copies_of_its_views() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let extra = view_create(&db, epics, "Board".into(), Layout::Board)
            .await
            .unwrap();
        view_set_sort(
            &db,
            extra.id,
            Sort {
                by: SortBy::Key,
                descending: false,
            },
        )
        .await
        .unwrap();

        let copy = list_duplicate(&db, epics).await.unwrap();

        let lists = nw_lists(&db).await;
        assert_eq!(
            names(&lists),
            ["Current sprint", "Epics", "Epics copy", "Open bugs"]
        );
        assert_dense(&positions(&lists));
        assert_eq!(list_id(&db, "Epics copy").await, copy);
        let original = views_of(&db, epics).await.unwrap();
        let copied = views_of(&db, copy).await.unwrap();
        let shape = |views: &[View]| -> Vec<_> {
            views
                .iter()
                .map(|v| {
                    (
                        v.name.clone(),
                        v.layout,
                        v.columns.clone(),
                        v.group_by,
                        v.sort,
                        v.position,
                        v.is_default,
                    )
                })
                .collect()
        };
        assert_eq!(shape(&copied), shape(&original));
        assert_eq!(
            text(
                &db,
                format!("SELECT filter FROM filter_list WHERE id = {copy}")
            )
            .await,
            text(
                &db,
                format!("SELECT filter FROM filter_list WHERE id = {epics}")
            )
            .await
        );
    }

    #[tokio::test]
    async fn moving_reorders_among_siblings_and_clamps_the_position() {
        let (_dir, db) = tracked_lab().await;
        let bugs_id = list_id(&db, "Open bugs").await;

        list_move(&db, bugs_id, 0).await.unwrap();
        let first = nw_lists(&db).await;
        list_move(&db, bugs_id, 99).await.unwrap();
        let last = nw_lists(&db).await;
        list_move(&db, bugs_id, -4).await.unwrap();
        let negative = nw_lists(&db).await;

        assert_eq!(names(&first), ["Open bugs", "Current sprint", "Epics"]);
        assert_eq!(names(&last), ["Current sprint", "Epics", "Open bugs"]);
        assert_eq!(names(&negative), ["Open bugs", "Current sprint", "Epics"]);
        for lists in [first, last, negative] {
            assert_dense(&positions(&lists));
        }
    }

    #[tokio::test]
    async fn deleting_removes_the_views_and_the_pins_and_closes_the_gap() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let other = list_id(&db, "Open bugs").await;
        execute(
            &db,
            "INSERT INTO pin (target_kind, target_id, created_at) VALUES ('issue', 'x', '2026-10-28T11:00:00Z')",
        )
        .await;
        db.write(move |tx, _| {
            for target in [epics, other] {
                tx.execute(
                    "INSERT INTO pin (target_kind, target_id, created_at)
                     VALUES ('filter_list', ?1, '2026-10-28T11:00:00Z')",
                    [target.to_string()],
                )?;
            }
            Ok(())
        })
        .await
        .unwrap();

        list_delete(&db, epics).await.unwrap();

        let lists = nw_lists(&db).await;
        assert_eq!(names(&lists), ["Current sprint", "Open bugs"]);
        assert_dense(&positions(&lists));
        assert_eq!(
            number(
                &db,
                format!("SELECT COUNT(*) FROM view WHERE list_id = {epics}")
            )
            .await,
            0
        );
        let pins = rows(
            &db,
            "SELECT target_kind, target_id FROM pin ORDER BY id",
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .await;
        assert_eq!(
            pins,
            [
                ("issue".to_string(), "x".to_string()),
                ("filter_list".to_string(), other.to_string())
            ]
        );
    }

    #[tokio::test]
    async fn deleting_a_home_list_closes_the_gap_in_home() {
        let (_dir, db) = tracked_lab().await;
        let everything = node_id(&db, "everything").await;
        let first = list_create(&db, viewer(None), everything, "First".into(), None)
            .await
            .unwrap();
        list_create(&db, viewer(None), everything, "Second".into(), None)
            .await
            .unwrap();

        list_delete(&db, first).await.unwrap();

        let home = rows(
            &db,
            "SELECT name, position FROM filter_list
             WHERE parent_id IS NULL AND kind IN ('pinned', 'list') ORDER BY position",
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .await;
        assert_eq!(names(&home), ["Bookmarks", "Second"]);
        assert_dense(&positions(&home));
    }

    #[tokio::test]
    async fn spaces_everything_and_the_built_in_lists_cannot_be_edited_as_lists() {
        let (_dir, db) = tracked_lab().await;
        let nodes_before = number(&db, "SELECT COUNT(*) FROM filter_list").await;

        for kind in ["space", "everything", "pinned", "viewed"] {
            let id = node_id(&db, kind).await;
            let errors = [
                list_rename(&db, id, "Renamed".into()).await.unwrap_err(),
                list_delete(&db, id).await.unwrap_err(),
                list_duplicate(&db, id).await.unwrap_err(),
                list_move(&db, id, 0).await.unwrap_err(),
                list_set_filter(&db, viewer(None), id, bugs())
                    .await
                    .unwrap_err(),
            ];

            for err in errors {
                assert_eq!(err.kind(), ErrorKind::InvalidInput, "{kind}");
            }
        }

        assert_eq!(
            number(&db, "SELECT COUNT(*) FROM filter_list").await,
            nodes_before
        );
        assert_eq!(
            number(
                &db,
                "SELECT COUNT(*) FROM filter_list WHERE name = 'Renamed'"
            )
            .await,
            0
        );
    }

    #[tokio::test]
    async fn setting_a_filter_stores_it_and_an_empty_one_clears_it() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;

        list_set_filter(&db, viewer(None), epics, bugs())
            .await
            .unwrap();
        let stored: serde_json::Value = serde_json::from_str(
            &text(
                &db,
                format!("SELECT filter FROM filter_list WHERE id = {epics}"),
            )
            .await,
        )
        .unwrap();
        list_set_filter(&db, viewer(None), epics, Filter::default())
            .await
            .unwrap();

        assert_eq!(
            stored,
            json!({ "conditions": [{ "field": "type", "op": "is", "value": "Bug" }] })
        );
        assert_eq!(
            number(
                &db,
                format!("SELECT filter IS NULL FROM filter_list WHERE id = {epics}")
            )
            .await,
            1
        );
    }

    #[tokio::test]
    async fn a_filter_with_an_unknown_custom_field_is_rejected_and_the_old_one_stays() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let before = text(
            &db,
            format!("SELECT filter FROM filter_list WHERE id = {epics}"),
        )
        .await;

        let err = list_set_filter(
            &db,
            viewer(None),
            epics,
            filter(vec![Condition::is(
                Field::Custom("customfield_99999".into()),
                "x",
            )]),
        )
        .await
        .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(
            text(
                &db,
                format!("SELECT filter FROM filter_list WHERE id = {epics}")
            )
            .await,
            before
        );
    }
}

mod the_look_of_filter_lists {
    use super::*;

    async fn nw_list(db: &Db, name: &str) -> ListNode {
        let tree = sidebar_tree(db, viewer(None)).await.unwrap();
        find_list(find_space(&tree, "NW"), name).clone()
    }

    #[tokio::test]
    async fn a_new_list_has_no_look() {
        let (_dir, db) = tracked_lab().await;

        let epics = nw_list(&db, "Epics").await;

        assert_eq!((epics.icon, epics.color), (None, None));
    }

    #[tokio::test]
    async fn icon_and_color_are_stored_trimmed_and_shown_in_the_tree() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;

        list_set_look(&db, epics, Some(" rocket ".into()), Some("5".into()))
            .await
            .unwrap();

        let node = nw_list(&db, "Epics").await;
        assert_eq!(node.icon.as_deref(), Some("rocket"));
        assert_eq!(node.color.as_deref(), Some("5"));
        let other = nw_list(&db, "Open bugs").await;
        assert_eq!((other.icon, other.color), (None, None));
    }

    #[tokio::test]
    async fn none_and_blank_values_clear_the_look() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        list_set_look(&db, epics, Some("🚀".into()), Some("5".into()))
            .await
            .unwrap();

        list_set_look(&db, epics, Some("  ".into()), None)
            .await
            .unwrap();

        let node = nw_list(&db, "Epics").await;
        assert_eq!((node.icon, node.color), (None, None));
    }

    #[tokio::test]
    async fn an_invalid_look_is_rejected_and_the_old_one_stays() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        list_set_look(&db, epics, Some("rocket".into()), Some("5".into()))
            .await
            .unwrap();

        let bad_icon = list_set_look(&db, epics, Some("ab c".into()), Some("6".into()))
            .await
            .unwrap_err();
        let bad_color = list_set_look(&db, epics, Some("star".into()), Some("0".into()))
            .await
            .unwrap_err();

        assert!(matches!(&bad_icon, AppError::InvalidField { field, .. } if field == "icon"));
        assert!(matches!(&bad_color, AppError::InvalidField { field, .. } if field == "color"));
        let node = nw_list(&db, "Epics").await;
        assert_eq!(node.icon.as_deref(), Some("rocket"));
        assert_eq!(node.color.as_deref(), Some("5"));
    }

    #[tokio::test]
    async fn a_duplicated_list_keeps_its_icon_and_color() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        list_set_look(&db, epics, Some("🚀".into()), Some("7".into()))
            .await
            .unwrap();

        list_duplicate(&db, epics).await.unwrap();

        let copy = nw_list(&db, "Epics copy").await;
        assert_eq!(copy.icon.as_deref(), Some("🚀"));
        assert_eq!(copy.color.as_deref(), Some("7"));
    }

    #[tokio::test]
    async fn the_look_of_an_unknown_list_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = list_set_look(&db, 9999, Some("rocket".into()), None)
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }
}

mod editing_views {
    use super::*;

    async fn space_views(db: &Db) -> Vec<View> {
        views_of(db, space_node_id(db, NW).await).await.unwrap()
    }

    #[tokio::test]
    async fn a_new_view_goes_last_with_the_apps_default_columns() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;

        let created = view_create(&db, space, "  Roadmap ".into(), Layout::Table)
            .await
            .unwrap();

        assert_eq!(created.name, "Roadmap");
        assert_eq!(created.layout, Layout::Table);
        assert_eq!(created.columns, defaults_of(&DEFAULT_COLUMNS));
        assert_eq!(created.group_by, GroupBy::Status);
        assert_eq!(created.position, 3);
        assert!(!created.is_default);
        assert_eq!(created.sort, Sort::default());
        assert_dense(&view_positions(&space_views(&db).await));
    }

    #[tokio::test]
    async fn new_views_start_with_the_spaces_default_columns_once_it_has_some() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;
        let epics = list_id(&db, "Epics").await;
        space_default_columns(
            &db,
            NW.into(),
            vec!["assignee".into(), "due".into(), "assignee".into()],
        )
        .await
        .unwrap();

        let in_space = view_create(&db, space, "Plan".into(), Layout::List)
            .await
            .unwrap();
        let in_list = view_create(&db, epics, "Plan".into(), Layout::List)
            .await
            .unwrap();

        assert_eq!(in_space.columns, defaults_of(&["assignee", "due"]));
        assert_eq!(in_list.columns, defaults_of(&["assignee", "due"]));
    }

    #[tokio::test]
    async fn a_space_default_needs_a_space_and_clean_column_ids() {
        let (_dir, db) = tracked_lab().await;

        let unknown = space_default_columns(&db, "99999".into(), vec!["assignee".into()])
            .await
            .unwrap_err();
        let empty_id = space_default_columns(&db, NW.into(), vec![" ".into()])
            .await
            .unwrap_err();

        assert_eq!(unknown.kind(), ErrorKind::NotFound);
        assert_eq!(empty_id.kind(), ErrorKind::InvalidInput);
    }

    #[tokio::test]
    async fn new_views_of_everything_group_by_project() {
        let (_dir, db) = tracked_lab().await;
        let everything = node_id(&db, "everything").await;

        let created = view_create(&db, everything, "By client".into(), Layout::Table)
            .await
            .unwrap();

        assert_eq!(created.group_by, GroupBy::Project);
        assert_eq!(created.position, 1);
    }

    #[tokio::test]
    async fn creating_a_view_needs_a_name_and_an_existing_level() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;

        let blank = view_create(&db, space, " ".into(), Layout::List)
            .await
            .unwrap_err();
        let nowhere = view_create(&db, 9999, "Lost".into(), Layout::List)
            .await
            .unwrap_err();

        assert_eq!(blank.kind(), ErrorKind::InvalidInput);
        assert_eq!(nowhere.kind(), ErrorKind::NotFound);
        assert_eq!(space_views(&db).await.len(), 3);
    }

    #[tokio::test]
    async fn renaming_trims_and_refuses_an_empty_name() {
        let (_dir, db) = tracked_lab().await;
        let board = space_views(&db).await[1].id;

        let renamed = view_rename(&db, board, " Kanban ".into()).await.unwrap();
        let err = view_rename(&db, board, "".into()).await.unwrap_err();

        assert_eq!(renamed.name, "Kanban");
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
    }

    #[tokio::test]
    async fn a_duplicate_sits_right_after_the_original_and_is_not_the_default() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;
        view_set_sort(
            &db,
            views[0].id,
            Sort {
                by: SortBy::Priority,
                descending: false,
            },
        )
        .await
        .unwrap();

        let copy = view_duplicate(&db, views[0].id).await.unwrap();

        let after = space_views(&db).await;
        assert_eq!(
            view_names(&after),
            ["All issues", "All issues copy", "Board", "Table"]
        );
        assert_dense(&view_positions(&after));
        assert_eq!(copy.position, 1);
        assert!(!copy.is_default);
        assert_eq!(copy.layout, Layout::List);
        assert_eq!(copy.columns, views[0].columns);
        assert_eq!(
            copy.sort,
            Sort {
                by: SortBy::Priority,
                descending: false
            }
        );
        assert!(after[0].is_default);
    }

    async fn stored_view_filter(db: &Db, view: i64) -> Option<String> {
        db.read(move |conn| {
            Ok(
                conn.query_row("SELECT filter FROM view WHERE id = ?1", [view], |row| {
                    row.get::<_, Option<String>>(0)
                })?,
            )
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    async fn a_view_filter_is_stored_and_counted_in_the_returned_view() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;
        let two = filter(vec![
            Condition::is(Field::Type, "Bug"),
            Condition::is(Field::Priority, "High"),
        ]);

        let set = view_set_filter(&db, viewer(None), view, two.clone())
            .await
            .unwrap();

        assert_eq!(set.own_conditions, 2);
        assert_eq!(
            list_conditions(&db, epics, Some(view)).await.unwrap().view,
            two.conditions
        );
        assert_eq!(views_of(&db, epics).await.unwrap()[0].own_conditions, 2);
    }

    #[tokio::test]
    async fn an_empty_view_filter_clears_the_stored_one() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_filter(&db, viewer(None), view, bugs())
            .await
            .unwrap();

        let cleared = view_set_filter(&db, viewer(None), view, filter(vec![]))
            .await
            .unwrap();

        assert_eq!(cleared.own_conditions, 0);
        assert_eq!(stored_view_filter(&db, view).await, None);
        assert!(
            list_conditions(&db, epics, Some(view))
                .await
                .unwrap()
                .view
                .is_empty()
        );
    }

    #[tokio::test]
    async fn a_view_filter_with_an_unknown_custom_field_is_rejected_and_the_old_one_stays() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_filter(&db, viewer(None), view, bugs())
            .await
            .unwrap();
        let before = stored_view_filter(&db, view).await;

        let err = view_set_filter(
            &db,
            viewer(None),
            view,
            filter(vec![Condition::is(
                Field::Custom("customfield_99999".into()),
                "x",
            )]),
        )
        .await
        .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert!(before.is_some());
        assert_eq!(stored_view_filter(&db, view).await, before);
    }

    #[tokio::test]
    async fn the_filter_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_filter(&db, viewer(None), 9999, bugs())
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_custom_field_used_in_a_view_filter_is_ticked_for_the_list_and_keeps_its_detail_box()
    {
        let (_dir, db) = tracked_lab().await;
        db.write(|tx, _| {
            tx.execute(
                "INSERT INTO cache.field (id, name, type) VALUES (?1, 'Reviewer', 'user')",
                [REVIEWER],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        taskboard_lib::field_choice::field_choice_set(&db, REVIEWER.into(), false, true)
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;

        view_set_filter(
            &db,
            viewer(Some(ME_ACCOUNT_ID)),
            view,
            filter(vec![Condition::is(Field::Custom(REVIEWER.into()), "me")]),
        )
        .await
        .unwrap();

        for (column, expected) in [("in_list", 1), ("in_detail", 1)] {
            assert_eq!(
                number(
                    &db,
                    format!("SELECT {column} FROM field_choice WHERE field_id = '{REVIEWER}'")
                )
                .await,
                expected,
                "{column}"
            );
        }
    }

    #[tokio::test]
    async fn a_filter_list_condition_on_a_custom_field_ticks_its_list_box() {
        let (_dir, db) = tracked_lab().await;
        db.write(|tx, _| {
            tx.execute(
                "INSERT INTO cache.field (id, name, type) VALUES (?1, 'Reviewer', 'user')",
                [REVIEWER],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        let epics = list_id(&db, "Epics").await;

        list_set_filter(
            &db,
            viewer(Some(ME_ACCOUNT_ID)),
            epics,
            filter(vec![Condition::is(Field::Custom(REVIEWER.into()), "me")]),
        )
        .await
        .unwrap();

        let rows = taskboard_lib::field_choice::field_choices(&db)
            .await
            .unwrap();
        let reviewer = rows.iter().find(|r| r.id == REVIEWER).unwrap();
        assert_eq!((reviewer.in_list, reviewer.in_detail), (true, false));
    }

    #[tokio::test]
    async fn duplicating_a_view_copies_its_filter() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_filter(&db, viewer(None), view, bugs())
            .await
            .unwrap();

        let copy = view_duplicate(&db, view).await.unwrap();

        assert_eq!(copy.own_conditions, 1);
        assert_eq!(
            list_conditions(&db, epics, Some(copy.id))
                .await
                .unwrap()
                .view,
            bugs().conditions
        );
    }

    #[tokio::test]
    async fn duplicating_a_list_copies_the_filters_of_its_views() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_filter(&db, viewer(None), view, bugs())
            .await
            .unwrap();

        let copy = list_duplicate(&db, epics).await.unwrap();

        let copied = views_of(&db, copy).await.unwrap();
        assert_eq!(copied[0].own_conditions, 1);
        assert_eq!(
            list_conditions(&db, copy, Some(copied[0].id))
                .await
                .unwrap()
                .view,
            bugs().conditions
        );
        assert!(copied[1..].iter().all(|v| v.own_conditions == 0));
    }

    #[tokio::test]
    async fn layout_group_and_sort_are_stored_per_view() {
        let (_dir, db) = tracked_lab().await;
        let id = space_views(&db).await[0].id;

        view_set_layout(&db, id, Layout::Table).await.unwrap();
        view_set_group(&db, id, GroupBy::Assignee).await.unwrap();
        let view = view_set_sort(
            &db,
            id,
            Sort {
                by: SortBy::Due,
                descending: false,
            },
        )
        .await
        .unwrap();

        assert_eq!(view.layout, Layout::Table);
        assert_eq!(view.group_by, GroupBy::Assignee);
        assert_eq!(
            view.sort,
            Sort {
                by: SortBy::Due,
                descending: false
            }
        );
        let others = space_views(&db).await;
        assert_eq!(others[1].layout, Layout::Board);
        assert_eq!(others[1].group_by, GroupBy::Status);
    }

    #[tokio::test]
    async fn columns_are_deduplicated_in_order_and_an_empty_id_is_refused() {
        let (_dir, db) = tracked_lab().await;
        let id = space_views(&db).await[0].id;

        let view = view_set_columns(
            &db,
            id,
            vec![
                " due ".into(),
                "assignee".into(),
                "due".into(),
                "customfield_10071".into(),
            ],
        )
        .await
        .unwrap();
        let err = view_set_columns(&db, id, vec!["assignee".into(), "  ".into()])
            .await
            .unwrap_err();

        assert_eq!(
            view.columns,
            defaults_of(&["due", "assignee", "customfield_10071"])
        );
        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(
            space_views(&db).await[0].columns,
            defaults_of(&["due", "assignee", "customfield_10071"])
        );
    }

    #[tokio::test]
    async fn moving_reorders_the_tabs_and_clamps_the_position() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;

        let first = view_move(&db, table, 0).await.unwrap();
        let last = view_move(&db, table, 99).await.unwrap();

        assert_eq!(view_names(&first), ["Table", "All issues", "Board"]);
        assert_eq!(view_names(&last), ["All issues", "Board", "Table"]);
        assert_dense(&view_positions(&first));
        assert_dense(&view_positions(&last));
        assert_eq!(
            last.iter().map(|v| v.is_default).collect::<Vec<_>>(),
            [true, false, false]
        );
    }

    #[tokio::test]
    async fn deleting_the_default_view_makes_the_first_remaining_one_the_default() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        let left = view_delete(&db, views[0].id).await.unwrap();

        assert_eq!(view_names(&left), ["Board", "Table"]);
        assert_dense(&view_positions(&left));
        assert_eq!(
            left.iter().map(|v| v.is_default).collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[tokio::test]
    async fn deleting_another_view_keeps_the_default_and_closes_the_gap() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        let left = view_delete(&db, views[1].id).await.unwrap();

        assert_eq!(view_names(&left), ["All issues", "Table"]);
        assert_dense(&view_positions(&left));
        assert_eq!(
            left.iter().map(|v| v.is_default).collect::<Vec<_>>(),
            [true, false]
        );
    }

    #[tokio::test]
    async fn the_last_view_of_a_level_cannot_be_deleted() {
        let (_dir, db) = tracked_lab().await;
        let epics = list_id(&db, "Epics").await;
        let only = views_of(&db, epics).await.unwrap()[0].id;

        let err = view_delete(&db, only).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(views_of(&db, epics).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_rename(&db, 9999, "Ghost".into()).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    fn widths(pairs: &[(&str, i64)]) -> BTreeMap<String, i64> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[tokio::test]
    async fn a_new_view_has_no_widths() {
        let (_dir, db) = tracked_lab().await;

        assert!(
            space_views(&db)
                .await
                .iter()
                .all(|view| view.widths.is_empty())
        );
    }

    #[tokio::test]
    async fn widths_are_stored_per_view_and_read_back_with_the_tabs() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        let table = view_set_widths(&db, views[2].id, widths(&[("assignee", 120), ("due", 90)]))
            .await
            .unwrap();

        assert_eq!(table.widths, widths(&[("assignee", 120), ("due", 90)]));
        let after = space_views(&db).await;
        assert_eq!(after[2].widths, table.widths);
        assert!(after[0].widths.is_empty());
    }

    #[tokio::test]
    async fn widths_outside_the_allowed_range_are_clamped() {
        let (_dir, db) = tracked_lab().await;
        let id = space_views(&db).await[2].id;

        let view = view_set_widths(
            &db,
            id,
            widths(&[
                ("a", 10),
                ("b", 48),
                ("c", 300),
                ("d", 800),
                ("e", 5000),
                ("f", -3),
            ]),
        )
        .await
        .unwrap();

        assert_eq!(
            view.widths,
            widths(&[
                ("a", 48),
                ("b", 48),
                ("c", 300),
                ("d", 800),
                ("e", 800),
                ("f", 48)
            ])
        );
    }

    #[tokio::test]
    async fn setting_widths_replaces_the_earlier_ones() {
        let (_dir, db) = tracked_lab().await;
        let id = space_views(&db).await[2].id;
        view_set_widths(&db, id, widths(&[("assignee", 120)]))
            .await
            .unwrap();

        let view = view_set_widths(&db, id, widths(&[("due", 90)]))
            .await
            .unwrap();

        assert_eq!(view.widths, widths(&[("due", 90)]));
    }

    #[tokio::test]
    async fn widths_of_an_unknown_view_are_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_widths(&db, 9999, widths(&[("due", 90)]))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_widths() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_widths(&db, table, widths(&[("assignee", 120)]))
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_widths(&db, epics_view, widths(&[("due", 77)]))
            .await
            .unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert_eq!(copy.widths, widths(&[("assignee", 120)]));
        assert_eq!(
            views_of(&db, copied_list).await.unwrap()[0].widths,
            widths(&[("due", 77)])
        );
    }

    #[tokio::test]
    async fn a_view_serializes_for_the_page_in_camel_case() {
        let (_dir, db) = tracked_lab().await;
        let space = space_node_id(&db, NW).await;
        let first = views_of(&db, space).await.unwrap().remove(0);

        assert_eq!(
            serde_json::to_value(&first).unwrap(),
            json!({
                "id": first.id,
                "listId": space,
                "name": "All issues",
                "layout": "list",
                "layouts": ["list", "board", "table"],
                "columns": ["assignee", "epic", "release", "priority"],
                "groupBy": "status",
                "sort": { "by": "updated", "descending": true },
                "widths": {},
                "wrapTitles": true,
                "inlineLabels": true,
                "collapsed": {},
                "openWith": null,
                "subtasks": "hidden",
                "onlyMine": false,
                "person": null,
                "meRules": null,
                "icon": null,
                "color": null,
                "position": 0,
                "isDefault": true,
                "ownConditions": 0,
            })
        );
    }

    #[tokio::test]
    async fn a_new_view_wraps_titles_by_default() {
        let (_dir, db) = tracked_lab().await;

        assert!(space_views(&db).await.iter().all(|view| view.wrap_titles));
    }

    #[tokio::test]
    async fn the_wrap_setting_is_stored_per_view_and_read_back_with_the_tabs() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        let table = view_set_wrap(&db, views[2].id, false).await.unwrap();

        assert!(!table.wrap_titles);
        let after = space_views(&db).await;
        assert!(!after[2].wrap_titles);
        assert!(after[0].wrap_titles);

        let back = view_set_wrap(&db, views[2].id, true).await.unwrap();
        assert!(back.wrap_titles);
    }

    #[tokio::test]
    async fn wrap_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_wrap(&db, 9999, false).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_wrap_setting() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_wrap(&db, table, false).await.unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_wrap(&db, epics_view, false).await.unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert!(!copy.wrap_titles);
        assert!(!views_of(&db, copied_list).await.unwrap()[0].wrap_titles);
    }

    #[tokio::test]
    async fn a_new_view_shows_labels_inline() {
        let (_dir, db) = tracked_lab().await;

        assert!(space_views(&db).await.iter().all(|view| view.inline_labels));
    }

    #[tokio::test]
    async fn the_inline_labels_setting_is_stored_per_view_and_read_back_with_the_tabs() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        let table = view_set_inline_labels(&db, views[2].id, false)
            .await
            .unwrap();

        assert!(!table.inline_labels);
        let after = space_views(&db).await;
        assert!(!after[2].inline_labels);
        assert!(after[0].inline_labels);

        let back = view_set_inline_labels(&db, views[2].id, true)
            .await
            .unwrap();
        assert!(back.inline_labels);
    }

    #[tokio::test]
    async fn inline_labels_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_inline_labels(&db, 9999, false).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_keeps_the_inline_labels_setting() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_inline_labels(&db, table, false).await.unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();

        assert!(!copy.inline_labels);
    }

    #[tokio::test]
    async fn a_new_view_follows_the_settings_for_opening_issues() {
        let (_dir, db) = tracked_lab().await;

        assert!(
            space_views(&db)
                .await
                .iter()
                .all(|view| view.open_with.is_none())
        );
    }

    #[tokio::test]
    async fn the_opening_choice_is_stored_per_view_and_can_be_cleared() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;
        let id = views[2].id;

        for choice in [Some(IssueOpening::Full), Some(IssueOpening::Preview), None] {
            let saved = view_set_open_with(&db, id, choice).await.unwrap();

            assert_eq!(saved.open_with, choice, "{choice:?}");
            assert_eq!(space_views(&db).await[2].open_with, choice, "{choice:?}");
            assert_eq!(space_views(&db).await[0].open_with, None, "{choice:?}");
        }
    }

    #[tokio::test]
    async fn opening_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_open_with(&db, 9999, Some(IssueOpening::Full))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_opening_choice() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_open_with(&db, table, Some(IssueOpening::Full))
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_open_with(&db, epics_view, Some(IssueOpening::Preview))
            .await
            .unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert_eq!(copy.open_with, Some(IssueOpening::Full));
        assert_eq!(
            views_of(&db, copied_list).await.unwrap()[0].open_with,
            Some(IssueOpening::Preview)
        );
    }

    #[tokio::test]
    async fn a_new_view_hides_subtasks() {
        let (_dir, db) = tracked_lab().await;

        assert!(
            space_views(&db)
                .await
                .iter()
                .all(|view| view.subtasks == SubtaskMode::Hidden)
        );
    }

    #[tokio::test]
    async fn the_subtask_mode_is_stored_per_view() {
        let (_dir, db) = tracked_lab().await;
        let id = space_views(&db).await[2].id;

        for mode in [
            SubtaskMode::Hierarchy,
            SubtaskMode::List,
            SubtaskMode::Hidden,
        ] {
            let saved = view_set_subtasks(&db, id, mode).await.unwrap();

            assert_eq!(saved.subtasks, mode, "{mode:?}");
            assert_eq!(space_views(&db).await[2].subtasks, mode, "{mode:?}");
            assert_eq!(
                space_views(&db).await[0].subtasks,
                SubtaskMode::Hidden,
                "{mode:?}"
            );
        }
    }

    #[tokio::test]
    async fn the_subtask_mode_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_subtasks(&db, 9999, SubtaskMode::List)
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_subtask_mode() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_subtasks(&db, table, SubtaskMode::Hierarchy)
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_subtasks(&db, epics_view, SubtaskMode::List)
            .await
            .unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert_eq!(copy.subtasks, SubtaskMode::Hierarchy);
        assert_eq!(
            views_of(&db, copied_list).await.unwrap()[0].subtasks,
            SubtaskMode::List
        );
    }

    #[tokio::test]
    async fn the_subtask_mode_serializes_in_camel_case() {
        let (_dir, db) = tracked_lab().await;
        let id = space_views(&db).await[0].id;

        let saved = view_set_subtasks(&db, id, SubtaskMode::Hierarchy)
            .await
            .unwrap();

        assert_eq!(
            serde_json::to_value(&saved).unwrap()["subtasks"],
            json!("hierarchy")
        );
    }

    #[tokio::test]
    async fn a_new_view_has_no_look() {
        let (_dir, db) = tracked_lab().await;

        assert!(
            space_views(&db)
                .await
                .iter()
                .all(|view| view.icon.is_none() && view.color.is_none())
        );
    }

    #[tokio::test]
    async fn a_views_look_is_stored_trimmed_and_cleared_with_none() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;
        let id = views[1].id;

        let saved = view_set_look(&db, id, Some(" rocket ".into()), Some("4".into()))
            .await
            .unwrap();
        let emoji = view_set_look(&db, id, Some("🚀".into()), None)
            .await
            .unwrap();
        let read_back = space_views(&db).await;
        let cleared = view_set_look(&db, id, None, None).await.unwrap();

        assert_eq!(saved.icon.as_deref(), Some("rocket"));
        assert_eq!(saved.color.as_deref(), Some("4"));
        assert_eq!(emoji.icon.as_deref(), Some("🚀"));
        assert_eq!(emoji.color, None);
        assert_eq!(read_back[1].icon.as_deref(), Some("🚀"));
        assert_eq!(
            (read_back[0].icon.clone(), read_back[0].color.clone()),
            (None, None)
        );
        assert_eq!((cleared.icon, cleared.color), (None, None));
    }

    #[tokio::test]
    async fn an_invalid_view_look_is_rejected_and_the_old_one_stays() {
        let (_dir, db) = tracked_lab().await;
        let id = space_views(&db).await[1].id;
        view_set_look(&db, id, Some("rocket".into()), Some("4".into()))
            .await
            .unwrap();

        let bad_icon = view_set_look(&db, id, Some("AB".into()), Some("5".into()))
            .await
            .unwrap_err();
        let bad_color = view_set_look(&db, id, Some("star".into()), Some("13".into()))
            .await
            .unwrap_err();

        assert!(matches!(&bad_icon, AppError::InvalidField { field, .. } if field == "icon"));
        assert!(matches!(&bad_color, AppError::InvalidField { field, .. } if field == "color"));
        let view = space_views(&db).await.remove(1);
        assert_eq!(view.icon.as_deref(), Some("rocket"));
        assert_eq!(view.color.as_deref(), Some("4"));
    }

    #[tokio::test]
    async fn the_look_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_look(&db, 9999, Some("rocket".into()), None)
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_look() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_look(&db, table, Some("check-circle".into()), Some("2".into()))
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_look(&db, epics_view, Some("🚀".into()), Some("7".into()))
            .await
            .unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert_eq!(copy.icon.as_deref(), Some("check-circle"));
        assert_eq!(copy.color.as_deref(), Some("2"));
        let copied_view = views_of(&db, copied_list).await.unwrap().remove(0);
        assert_eq!(copied_view.icon.as_deref(), Some("🚀"));
        assert_eq!(copied_view.color.as_deref(), Some("7"));
    }

    fn overrides(pairs: &[(&str, bool)]) -> BTreeMap<String, bool> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[tokio::test]
    async fn a_new_view_has_no_collapsed_overrides() {
        let (_dir, db) = tracked_lab().await;

        assert!(
            space_views(&db)
                .await
                .iter()
                .all(|view| view.collapsed.is_empty())
        );
    }

    #[tokio::test]
    async fn collapsing_and_expanding_columns_is_stored_per_status_and_read_back() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        view_set_column_collapsed(&db, views[0].id, "10001".into(), true)
            .await
            .unwrap();
        let edited = view_set_column_collapsed(&db, views[0].id, "10002".into(), false)
            .await
            .unwrap();

        assert_eq!(
            edited.collapsed,
            overrides(&[("10001", true), ("10002", false)])
        );
        let after = space_views(&db).await;
        assert_eq!(
            after[0].collapsed,
            overrides(&[("10001", true), ("10002", false)])
        );
        assert!(after[1].collapsed.is_empty());

        let flipped = view_set_column_collapsed(&db, views[0].id, "10001".into(), false)
            .await
            .unwrap();
        assert_eq!(
            flipped.collapsed,
            overrides(&[("10001", false), ("10002", false)])
        );
    }

    #[tokio::test]
    async fn collapsing_a_column_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_column_collapsed(&db, 9999, "10001".into(), true)
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_collapsed_columns() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_column_collapsed(&db, table, "10001".into(), true)
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_column_collapsed(&db, epics_view, "10002".into(), false)
            .await
            .unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert_eq!(copy.collapsed, overrides(&[("10001", true)]));
        assert_eq!(
            views_of(&db, copied_list).await.unwrap()[0].collapsed,
            overrides(&[("10002", false)])
        );
    }

    #[tokio::test]
    async fn a_view_starts_with_the_me_chip_off() {
        let (_dir, db) = tracked_lab().await;

        let flags: Vec<bool> = space_views(&db).await.iter().map(|v| v.only_mine).collect();

        assert_eq!(flags, [false, false, false]);
    }

    #[tokio::test]
    async fn setting_the_me_chip_is_stored_returned_and_limited_to_that_view() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        let on = view_set_only_mine(&db, views[1].id, true).await.unwrap();

        assert!(on.only_mine);
        let flags: Vec<bool> = space_views(&db).await.iter().map(|v| v.only_mine).collect();
        assert_eq!(flags, [false, true, false]);
        let off = view_set_only_mine(&db, views[1].id, false).await.unwrap();
        assert!(!off.only_mine);
    }

    #[tokio::test]
    async fn the_me_chip_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_only_mine(&db, 9999, true).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_me_chip() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_only_mine(&db, table, true).await.unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_only_mine(&db, epics_view, true).await.unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert!(copy.only_mine);
        assert!(views_of(&db, copied_list).await.unwrap()[0].only_mine);
    }

    #[tokio::test]
    async fn a_view_starts_with_no_person_chip() {
        let (_dir, db) = tracked_lab().await;

        let people: Vec<Option<String>> = space_views(&db)
            .await
            .into_iter()
            .map(|v| v.person)
            .collect();

        assert_eq!(people, [None, None, None]);
    }

    #[tokio::test]
    async fn setting_the_person_chip_is_stored_returned_and_limited_to_that_view() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        let set = view_set_person(&db, views[1].id, Some("acc-bea".into()))
            .await
            .unwrap();

        assert_eq!(set.person.as_deref(), Some("acc-bea"));
        let people: Vec<Option<String>> = space_views(&db)
            .await
            .into_iter()
            .map(|v| v.person)
            .collect();
        assert_eq!(people, [None, Some("acc-bea".to_string()), None]);
    }

    #[tokio::test]
    async fn clearing_the_person_chip_shows_everyone_again() {
        let (_dir, db) = tracked_lab().await;
        let view = space_views(&db).await[1].id;
        view_set_person(&db, view, Some("acc-bea".into()))
            .await
            .unwrap();

        let cleared = view_set_person(&db, view, None).await.unwrap();

        assert_eq!(cleared.person, None);
        assert_eq!(space_views(&db).await[1].person, None);
    }

    #[tokio::test]
    async fn the_person_chip_of_an_unknown_view_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_person(&db, 9999, Some("acc-bea".into()))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_person_chip() {
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_person(&db, table, Some("acc-bea".into()))
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_person(&db, epics_view, Some("acc-dan".into()))
            .await
            .unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert_eq!(copy.person.as_deref(), Some("acc-bea"));
        assert_eq!(
            views_of(&db, copied_list).await.unwrap()[0]
                .person
                .as_deref(),
            Some("acc-dan")
        );
    }

    #[tokio::test]
    async fn a_view_starts_with_no_me_rules_of_its_own() {
        let (_dir, db) = tracked_lab().await;

        let rules: Vec<_> = space_views(&db)
            .await
            .into_iter()
            .map(|v| v.me_rules)
            .collect();

        assert_eq!(rules, [None, None, None]);
    }

    #[tokio::test]
    async fn setting_the_me_rules_is_stored_returned_and_limited_to_that_view() {
        use taskboard_lib::me_mode::MeMatch;
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;
        let own = vec![
            MeMatch::Mentioned,
            MeMatch::Field {
                field: "reporter".into(),
            },
        ];

        let set = view_set_me_rules(&db, views[1].id, Some(own.clone()))
            .await
            .unwrap();

        assert_eq!(set.me_rules, Some(own.clone()));
        let rules: Vec<_> = space_views(&db)
            .await
            .into_iter()
            .map(|v| v.me_rules)
            .collect();
        assert_eq!(rules, [None, Some(own), None]);
    }

    #[tokio::test]
    async fn an_empty_list_of_me_rules_is_kept_apart_from_none() {
        let (_dir, db) = tracked_lab().await;
        let view = space_views(&db).await[1].id;

        let set = view_set_me_rules(&db, view, Some(vec![])).await.unwrap();

        assert_eq!(set.me_rules, Some(vec![]));
        assert_eq!(space_views(&db).await[1].me_rules, Some(vec![]));
    }

    #[tokio::test]
    async fn clearing_the_me_rules_follows_the_apps_again() {
        use taskboard_lib::me_mode::MeMatch;
        let (_dir, db) = tracked_lab().await;
        let view = space_views(&db).await[1].id;
        view_set_me_rules(&db, view, Some(vec![MeMatch::Subtasks]))
            .await
            .unwrap();

        let cleared = view_set_me_rules(&db, view, None).await.unwrap();

        assert_eq!(cleared.me_rules, None);
        assert_eq!(space_views(&db).await[1].me_rules, None);
    }

    #[tokio::test]
    async fn the_me_rules_of_an_unknown_view_are_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = view_set_me_rules(&db, 9999, Some(vec![]))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_duplicate_view_and_a_duplicate_list_keep_the_me_rules() {
        use taskboard_lib::me_mode::MeMatch;
        let (_dir, db) = tracked_lab().await;
        let table = space_views(&db).await[2].id;
        view_set_me_rules(&db, table, Some(vec![MeMatch::Mentioned]))
            .await
            .unwrap();
        let epics = list_id(&db, "Epics").await;
        let epics_view = views_of(&db, epics).await.unwrap()[0].id;
        view_set_me_rules(&db, epics_view, Some(vec![]))
            .await
            .unwrap();

        let copy = view_duplicate(&db, table).await.unwrap();
        let copied_list = list_duplicate(&db, epics).await.unwrap();

        assert_eq!(copy.me_rules, Some(vec![MeMatch::Mentioned]));
        assert_eq!(
            views_of(&db, copied_list).await.unwrap()[0].me_rules,
            Some(vec![])
        );
    }

    #[tokio::test]
    async fn seeding_the_me_chip_turns_it_on_for_the_given_views_and_skips_unknown_ids() {
        let (_dir, db) = tracked_lab().await;
        let views = space_views(&db).await;

        seed_only_mine(&db, vec![views[0].id, views[2].id, 9999])
            .await
            .unwrap();

        let flags: Vec<bool> = space_views(&db).await.iter().map(|v| v.only_mine).collect();
        assert_eq!(flags, [true, false, true]);
    }

    #[tokio::test]
    async fn seeding_the_me_chip_for_no_views_changes_nothing() {
        let (_dir, db) = tracked_lab().await;

        seed_only_mine(&db, Vec::new()).await.unwrap();

        assert!(space_views(&db).await.iter().all(|v| !v.only_mine));
    }
}

mod editing_spaces {
    use super::*;

    async fn two_spaces() -> (TempDir, Db) {
        let (dir, db) = tracked_lab().await;
        track_project(&db, NWS.into(), true).await.unwrap();
        (dir, db)
    }

    #[tokio::test]
    async fn name_icon_color_and_client_are_stored_and_shown_in_the_tree() {
        let (_dir, db) = tracked_lab().await;

        space_update(
            &db,
            NW.into(),
            SpaceUpdate {
                name: Some("  Storefront ".into()),
                icon: Some(" S ".into()),
                color: Some("3".into()),
                client: Some(" Northwind ".into()),
            },
        )
        .await
        .unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        let space = find_space(&tree, "NW");
        assert_eq!(space.name, "Storefront");
        assert_eq!(space.icon.as_deref(), Some("S"));
        assert_eq!(space.color.as_deref(), Some("3"));
        assert_eq!(space.client.as_deref(), Some("Northwind"));
    }

    #[tokio::test]
    async fn blank_values_go_back_to_null_and_the_tree_shows_the_project_name() {
        let (_dir, db) = tracked_lab().await;
        space_update(
            &db,
            NW.into(),
            SpaceUpdate {
                name: Some("Storefront".into()),
                icon: Some("S".into()),
                color: Some("3".into()),
                client: Some("Northwind".into()),
            },
        )
        .await
        .unwrap();

        space_update(
            &db,
            NW.into(),
            SpaceUpdate {
                name: Some("  ".into()),
                icon: Some("".into()),
                color: Some(" ".into()),
                client: None,
            },
        )
        .await
        .unwrap();

        let stored = rows(
            &db,
            "SELECT name IS NULL, icon IS NULL, color IS NULL, client IS NULL FROM space WHERE project_id = '10001'",
            |row| {
                Ok([row.get::<_, i64>(0)?, row.get(1)?, row.get(2)?, row.get(3)?])
            },
        )
        .await;
        assert_eq!(stored, [[1, 1, 1, 1]]);
        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        let space = find_space(&tree, "NW");
        assert_eq!(space.name, "Website relaunch");
        assert_eq!(space.icon, None);
        assert_eq!(space.color, None);
        assert_eq!(space.client, None);
    }

    #[tokio::test]
    async fn a_name_equal_to_the_project_name_is_stored_as_null() {
        let (_dir, db) = tracked_lab().await;
        let name_is_null = || {
            rows(
                &db,
                "SELECT name IS NULL FROM space WHERE project_id = '10001'",
                |row| row.get::<_, i64>(0),
            )
        };

        space_update(
            &db,
            NW.into(),
            SpaceUpdate {
                name: Some("Website relaunch".into()),
                ..SpaceUpdate::default()
            },
        )
        .await
        .unwrap();

        assert_eq!(name_is_null().await, [1]);
        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        let space = find_space(&tree, "NW");
        assert_eq!(space.name, "Website relaunch");
        assert_eq!(space.project_name, "Website relaunch");

        space_update(
            &db,
            NW.into(),
            SpaceUpdate {
                name: Some("Storefront".into()),
                ..SpaceUpdate::default()
            },
        )
        .await
        .unwrap();

        assert_eq!(name_is_null().await, [0]);
        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        let space = find_space(&tree, "NW");
        assert_eq!(space.name, "Storefront");
        assert_eq!(space.project_name, "Website relaunch");
    }

    #[tokio::test]
    async fn an_icon_must_be_one_letter_digit_or_emoji_or_a_line_icon_name() {
        let (_dir, db) = tracked_lab().await;

        for icon in ["AB", "ÄÖ", "1 2"] {
            let err = space_update(
                &db,
                NW.into(),
                SpaceUpdate {
                    icon: Some(icon.into()),
                    ..SpaceUpdate::default()
                },
            )
            .await
            .unwrap_err();

            assert!(
                matches!(&err, AppError::InvalidField { field, .. } if field == "icon"),
                "{icon}: {err:?}"
            );
        }
        for icon in ["7", "ä", "🚀", "rocket", "check-circle"] {
            space_update(
                &db,
                NW.into(),
                SpaceUpdate {
                    icon: Some(icon.into()),
                    ..SpaceUpdate::default()
                },
            )
            .await
            .unwrap();

            let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
            assert_eq!(find_space(&tree, "NW").icon.as_deref(), Some(icon));
        }
    }

    #[tokio::test]
    async fn a_color_must_be_a_tile_number_from_one_to_twelve() {
        let (_dir, db) = tracked_lab().await;

        for color in ["13", "0", "red", "-1"] {
            let err = space_update(
                &db,
                NW.into(),
                SpaceUpdate {
                    color: Some(color.into()),
                    ..SpaceUpdate::default()
                },
            )
            .await
            .unwrap_err();

            assert!(
                matches!(&err, AppError::InvalidField { field, .. } if field == "color"),
                "{color}: {err:?}"
            );
        }
        for color in ["1", "5", "6", "7", "12"] {
            space_update(
                &db,
                NW.into(),
                SpaceUpdate {
                    color: Some(color.into()),
                    ..SpaceUpdate::default()
                },
            )
            .await
            .unwrap();
        }
    }

    #[tokio::test]
    async fn a_rejected_update_changes_nothing() {
        let (_dir, db) = tracked_lab().await;
        space_update(
            &db,
            NW.into(),
            SpaceUpdate {
                name: Some("Storefront".into()),
                ..SpaceUpdate::default()
            },
        )
        .await
        .unwrap();

        let err = space_update(
            &db,
            NW.into(),
            SpaceUpdate {
                name: Some("Renamed".into()),
                icon: Some("AB".into()),
                ..SpaceUpdate::default()
            },
        )
        .await
        .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::InvalidInput);
        assert_eq!(
            text(&db, "SELECT name FROM space WHERE project_id = '10001'").await,
            "Storefront"
        );
    }

    #[tokio::test]
    async fn updating_or_moving_a_project_without_a_space_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let update = space_update(&db, "99999".into(), SpaceUpdate::default())
            .await
            .unwrap_err();
        let moved = space_move(&db, "99999".into(), 0).await.unwrap_err();

        assert_eq!(update.kind(), ErrorKind::NotFound);
        assert_eq!(moved.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn a_spaces_accent_is_stored_shown_in_the_tree_and_cleared_with_none() {
        let (_dir, db) = two_spaces().await;
        let accent_of = |key: &'static str| {
            let db = db.clone();
            async move {
                let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
                find_space(&tree, key).accent
            }
        };
        assert_eq!(accent_of("NW").await, None);

        space_set_accent(&db, NW.into(), Some(Accent::Teal))
            .await
            .unwrap();

        assert_eq!(accent_of("NW").await, Some(Accent::Teal));
        assert_eq!(
            text(&db, "SELECT accent FROM space WHERE project_id = '10001'").await,
            "teal"
        );
        assert_eq!(accent_of("NWS").await, None);

        space_set_accent(&db, NW.into(), None).await.unwrap();

        assert_eq!(accent_of("NW").await, None);
    }

    #[tokio::test]
    async fn an_unknown_stored_accent_shows_as_system_in_the_tree() {
        let (_dir, db) = tracked_lab().await;
        execute(
            &db,
            "UPDATE space SET accent = 'chartreuse' WHERE project_id = '10001'",
        )
        .await;

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

        assert_eq!(find_space(&tree, "NW").accent, Some(Accent::System));
    }

    #[tokio::test]
    async fn an_old_stored_accent_shows_as_its_nearest_hue_in_the_tree() {
        for (stored, expected) in [
            (
                "UPDATE space SET accent = 'pink' WHERE project_id = '10001'",
                Accent::Magenta,
            ),
            (
                "UPDATE space SET accent = 'yellow' WHERE project_id = '10001'",
                Accent::Gold,
            ),
            (
                "UPDATE space SET accent = 'green' WHERE project_id = '10001'",
                Accent::Teal,
            ),
        ] {
            let (_dir, db) = tracked_lab().await;
            execute(&db, stored).await;

            let tree = sidebar_tree(&db, viewer(None)).await.unwrap();

            assert_eq!(find_space(&tree, "NW").accent, Some(expected), "{stored}");
        }
    }

    #[tokio::test]
    async fn setting_the_accent_of_a_project_without_a_space_is_not_found() {
        let (_dir, db) = tracked_lab().await;

        let err = space_set_accent(&db, "99999".into(), Some(Accent::Red))
            .await
            .unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
    }

    #[tokio::test]
    async fn moving_a_space_reorders_the_tree_and_keeps_positions_dense() {
        let (_dir, db) = two_spaces().await;

        space_move(&db, NWS.into(), 0).await.unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        assert_eq!(
            tree.spaces
                .iter()
                .map(|s| s.key.as_str())
                .collect::<Vec<_>>(),
            ["NWS", "NW"]
        );
        let stored = rows(&db, "SELECT position FROM space ORDER BY position", |row| {
            row.get::<_, i64>(0)
        })
        .await;
        assert_dense(&stored);

        space_move(&db, NWS.into(), 99).await.unwrap();
        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        assert_eq!(
            tree.spaces
                .iter()
                .map(|s| s.key.as_str())
                .collect::<Vec<_>>(),
            ["NW", "NWS"]
        );
    }

    #[tokio::test]
    async fn moving_a_space_orders_only_tracked_spaces() {
        const LUM: &str = "10003";
        let spaces = |tree: &SidebarTree| {
            tree.spaces
                .iter()
                .map(|s| s.key.clone())
                .collect::<Vec<_>>()
        };
        let (_dir, db) = two_spaces().await;
        execute(
            &db,
            "INSERT INTO cache.space (id, key, name, raw) VALUES ('10003', 'LUM', 'Lumen iOS app', '{}')",
        )
        .await;
        track_project(&db, LUM.into(), true).await.unwrap();
        track_project(&db, NWS.into(), false).await.unwrap();

        space_move(&db, LUM.into(), 0).await.unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        assert_eq!(spaces(&tree), ["LUM", "NW"]);

        space_move(&db, NW.into(), 0).await.unwrap();
        space_move(&db, NW.into(), 1).await.unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        assert_eq!(spaces(&tree), ["LUM", "NW"]);

        space_move(&db, LUM.into(), 0).await.unwrap();
        track_project(&db, NWS.into(), true).await.unwrap();

        let tree = sidebar_tree(&db, viewer(None)).await.unwrap();
        let keys = spaces(&tree);
        let position = |key: &str| keys.iter().position(|k| k == key).unwrap();
        assert_eq!(keys.len(), 3);
        assert!(position("LUM") < position("NW"), "{keys:?}");
    }
}
