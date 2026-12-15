//! The main window's place on temp folders: where a fresh store starts, how a level opens and remembers its
//! view, how a vanished level or view falls back, how the Space shortcuts step and what survives a restart.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::Utc;
use tempfile::TempDir;

use taskboard_lib::connection::track_project;
use taskboard_lib::db::Db;
use taskboard_lib::error::ErrorKind;
use taskboard_lib::lists::{Viewer, list_create, list_delete, space_move};
use taskboard_lib::nav::{Direction, Location, Nav, NavStore, ShownTab, Tab};
use taskboard_lib::test_support::temp_config_dir;
use taskboard_lib::views::{View, view_delete, views_of};

const NW: &str = "10001";
const NWS: &str = "10002";
const LUM: &str = "10003";

async fn id_where(db: &Db, condition: impl Into<String>) -> i64 {
    let condition = condition.into();
    db.read(move |conn| {
        let sql = format!("SELECT id FROM filter_list WHERE {condition} ORDER BY id LIMIT 1");
        Ok(conn.query_row(&sql, [], |row| row.get::<_, i64>(0))?)
    })
    .await
    .unwrap()
}

async fn everything(db: &Db) -> i64 {
    id_where(db, "kind = 'everything'").await
}

async fn bookmarks(db: &Db) -> i64 {
    id_where(db, "kind = 'pinned'").await
}

async fn space(db: &Db, project_id: &'static str) -> i64 {
    id_where(
        db,
        match project_id {
            NW => "kind = 'space' AND project_id = '10001'",
            NWS => "kind = 'space' AND project_id = '10002'",
            _ => "kind = 'space' AND project_id = '10003'",
        },
    )
    .await
}

async fn epics(db: &Db) -> i64 {
    id_where(db, "name = 'Epics' AND parent_id = (SELECT id FROM filter_list WHERE kind = 'space' AND project_id = '10001')").await
}

async fn views(db: &Db, list_id: i64) -> Vec<View> {
    views_of(db, list_id).await.unwrap()
}

async fn view_named(db: &Db, list_id: i64, name: &str) -> i64 {
    views(db, list_id)
        .await
        .into_iter()
        .find(|v| v.name == name)
        .unwrap_or_else(|| panic!("no view {name}"))
        .id
}

async fn default_view(db: &Db, list_id: i64) -> i64 {
    views(db, list_id)
        .await
        .into_iter()
        .find(|v| v.is_default)
        .unwrap()
        .id
}

async fn at_default(db: &Db, list_id: i64) -> Location {
    Location {
        list_id,
        view_id: default_view(db, list_id).await,
    }
}

fn place(nav: &Nav) -> Location {
    nav.location.expect("a place")
}

/// Three tracked Spaces in the sidebar order LUM, NW, NWS (not the order they were tracked in).
async fn lab() -> (TempDir, Db) {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    db.write(|tx, _| {
        tx.execute_batch(
            "INSERT INTO cache.space (id, key, name, raw) VALUES
               ('10001', 'NW', 'Website relaunch', '{}'),
               ('10002', 'NWS', 'Northwind support', '{}'),
               ('10003', 'LUM', 'Lumen iOS app', '{}')",
        )?;
        Ok(())
    })
    .await
    .unwrap();
    for id in [NW, NWS, LUM] {
        track_project(&db, id.into(), true).await.unwrap();
    }
    space_move(&db, LUM.into(), 0).await.unwrap();
    space_move(&db, NW.into(), 1).await.unwrap();
    space_move(&db, NWS.into(), 2).await.unwrap();
    (dir, db)
}

async fn bare_lab() -> (TempDir, Db) {
    let dir = temp_config_dir();
    let db = Db::open(dir.path()).unwrap();
    (dir, db)
}

mod the_starting_place {
    use super::*;

    #[tokio::test]
    async fn a_fresh_store_opens_everything_at_its_default_view() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());

        let current = nav.current(&db).await.unwrap();

        let everything = everything(&db).await;
        assert_eq!(place(&current), at_default(&db, everything).await);
        assert_eq!(current.expanded, Vec::<i64>::new());
    }

    #[tokio::test]
    async fn the_place_serializes_for_the_page_in_camel_case() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.set_expanded(&db, vec![7]).await.unwrap();

        let current = nav.current(&db).await.unwrap();

        let everything = everything(&db).await;
        let at = serde_json::json!({
            "listId": everything,
            "viewId": default_view(&db, everything).await,
        });
        assert_eq!(
            serde_json::to_value(&current).unwrap(),
            serde_json::json!({
                "location": at,
                "expanded": [7],
                "tabs": [{ "id": current.active_tab, "location": at }],
                "activeTab": current.active_tab,
                "issue": null,
                "canBack": false,
                "canForward": false,
            })
        );
    }
}

mod going_to_a_level {
    use super::*;

    #[tokio::test]
    async fn a_level_opens_at_its_default_view() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;

        let current = nav.go(&db, nw, None).await.unwrap();

        assert_eq!(place(&current), at_default(&db, nw).await);
        assert_eq!(nav.current(&db).await.unwrap(), current);
    }

    #[tokio::test]
    async fn a_level_opens_at_the_requested_view() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let table = view_named(&db, nw, "Table").await;

        let current = nav.go(&db, nw, Some(table)).await.unwrap();

        assert_eq!(
            place(&current),
            Location {
                list_id: nw,
                view_id: table
            }
        );
    }

    #[tokio::test]
    async fn a_filter_list_opens_at_its_own_view() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let epics = epics(&db).await;

        let current = nav.go(&db, epics, None).await.unwrap();

        assert_eq!(place(&current), at_default(&db, epics).await);
    }

    #[tokio::test]
    async fn a_view_of_another_level_is_ignored() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        let foreign = view_named(&db, nws, "Board").await;

        let current = nav.go(&db, nw, Some(foreign)).await.unwrap();

        assert_eq!(place(&current), at_default(&db, nw).await);
    }

    #[tokio::test]
    async fn a_foreign_view_falls_back_to_the_levels_last_view() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        let board = view_named(&db, nw, "Board").await;
        nav.go(&db, nw, Some(board)).await.unwrap();
        let foreign = view_named(&db, nws, "Table").await;

        let current = nav.go(&db, nw, Some(foreign)).await.unwrap();

        assert_eq!(
            place(&current),
            Location {
                list_id: nw,
                view_id: board
            }
        );
    }

    #[tokio::test]
    async fn an_unknown_list_is_not_found_and_the_place_stays() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let before = nav.go(&db, nw, None).await.unwrap();

        let err = nav.go(&db, 9999, None).await.unwrap_err();

        assert_eq!(err.kind(), ErrorKind::NotFound);
        assert_eq!(nav.current(&db).await.unwrap(), before);
    }
}

mod remembering_views {
    use super::*;

    #[tokio::test]
    async fn each_level_returns_to_the_view_it_showed_last() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let a = space(&db, NW).await;
        let b = space(&db, NWS).await;
        let board = view_named(&db, a, "Board").await;
        nav.go(&db, a, Some(board)).await.unwrap();
        nav.go(&db, b, None).await.unwrap();

        let back = nav.go(&db, a, None).await.unwrap();

        assert_eq!(
            place(&back),
            Location {
                list_id: a,
                view_id: board
            }
        );
        let other = nav.go(&db, b, None).await.unwrap();
        assert_eq!(place(&other), at_default(&db, b).await);
    }

    #[tokio::test]
    async fn the_place_and_the_last_views_survive_a_restart() {
        let (dir, db) = lab().await;
        let a = space(&db, NW).await;
        let b = space(&db, NWS).await;
        let board = view_named(&db, a, "Board").await;
        let table = view_named(&db, b, "Table").await;
        {
            let nav = NavStore::open(dir.path());
            nav.go(&db, a, Some(board)).await.unwrap();
            nav.go(&db, b, Some(table)).await.unwrap();
        }

        let reopened = NavStore::open(dir.path());

        assert_eq!(
            place(&reopened.current(&db).await.unwrap()),
            Location {
                list_id: b,
                view_id: table
            }
        );
        let back = reopened.go(&db, a, None).await.unwrap();
        assert_eq!(
            place(&back),
            Location {
                list_id: a,
                view_id: board
            }
        );
    }

    #[tokio::test]
    async fn the_expanded_spaces_survive_a_restart() {
        let (dir, db) = lab().await;
        let a = space(&db, NW).await;
        let b = space(&db, LUM).await;
        let nav = NavStore::open(dir.path());

        let set = nav.set_expanded(&db, vec![a, b]).await.unwrap();

        assert_eq!(set.expanded, [a, b]);
        let reopened = NavStore::open(dir.path());
        assert_eq!(reopened.current(&db).await.unwrap().expanded, [a, b]);
    }

    #[tokio::test]
    async fn setting_the_expanded_spaces_leaves_the_place_alone() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let at = nav.go(&db, nw, None).await.unwrap();

        let set = nav.set_expanded(&db, vec![nw]).await.unwrap();

        assert_eq!(set.location, at.location);
    }
}

mod vanished_places {
    use super::*;

    #[tokio::test]
    async fn a_deleted_list_sends_the_place_back_to_everything() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let epics = epics(&db).await;
        nav.go(&db, epics, None).await.unwrap();

        list_delete(&db, epics).await.unwrap();

        let current = nav.current(&db).await.unwrap();
        let everything = everything(&db).await;
        assert_eq!(place(&current), at_default(&db, everything).await);
    }

    #[tokio::test]
    async fn a_deleted_view_falls_back_to_the_levels_default() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let board = view_named(&db, nw, "Board").await;
        nav.go(&db, nw, Some(board)).await.unwrap();

        view_delete(&db, board).await.unwrap();

        let current = nav.current(&db).await.unwrap();
        assert_eq!(place(&current), at_default(&db, nw).await);
    }

    #[tokio::test]
    async fn going_to_a_level_after_its_remembered_view_was_deleted_opens_the_default() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        let board = view_named(&db, nw, "Board").await;
        nav.go(&db, nw, Some(board)).await.unwrap();
        nav.go(&db, nws, None).await.unwrap();
        view_delete(&db, board).await.unwrap();

        let current = nav.go(&db, nw, None).await.unwrap();

        assert_eq!(place(&current), at_default(&db, nw).await);
    }
}

mod forgetting_deleted_places {
    use super::*;
    use taskboard_lib::nav::forget_deleted;
    use taskboard_lib::store::places::{PlaceStore, ViewPlace};
    use taskboard_lib::views::{Layout, view_create};

    fn scrolled(scroll_top: f64) -> ViewPlace {
        ViewPlace {
            scroll_top,
            ..ViewPlace::default()
        }
    }

    /// A view added last to NW, so deleting it frees the highest view id and the next view gets it again.
    async fn newest_view(db: &Db, name: &str) -> View {
        let nw = space(db, NW).await;
        view_create(db, nw, name.into(), Layout::List)
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_new_view_with_a_deleted_views_id_does_not_open_at_the_deleted_views_place() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let places = PlaceStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        let roadmap = newest_view(&db, "Roadmap").await;
        nav.go(&db, nw, Some(roadmap.id)).await.unwrap();
        nav.go(&db, nws, None).await.unwrap();
        places.set(nw, roadmap.id, scrolled(80.0)).await.unwrap();
        view_delete(&db, roadmap.id).await.unwrap();
        forget_deleted(&db, &nav, &places).await;

        let reused = newest_view(&db, "Backlog").await;

        assert_eq!(reused.id, roadmap.id);
        assert_eq!(places.get(nw, reused.id), None);
        let current = nav.go(&db, nw, None).await.unwrap();
        assert_eq!(place(&current), at_default(&db, nw).await);
    }

    #[tokio::test]
    async fn places_of_views_that_still_exist_are_kept() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let places = PlaceStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        let board = view_named(&db, nw, "Board").await;
        let roadmap = newest_view(&db, "Roadmap").await;
        nav.go(&db, nw, Some(board)).await.unwrap();
        nav.go(&db, nws, None).await.unwrap();
        places.set(nw, board, scrolled(55.0)).await.unwrap();
        view_delete(&db, roadmap.id).await.unwrap();

        forget_deleted(&db, &nav, &places).await;

        assert_eq!(places.get(nw, board), Some(scrolled(55.0)));
        let current = nav.go(&db, nw, None).await.unwrap();
        assert_eq!(
            place(&current),
            Location {
                list_id: nw,
                view_id: board
            }
        );
    }

    #[tokio::test]
    async fn a_new_list_with_a_deleted_lists_id_starts_without_its_place() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let places = PlaceStore::open(dir.path());
        let sprint = home_list(&db, "Sprint review").await;
        let sprint_view = default_view(&db, sprint).await;
        places
            .set(sprint, sprint_view, scrolled(120.0))
            .await
            .unwrap();
        list_delete(&db, sprint).await.unwrap();
        forget_deleted(&db, &nav, &places).await;

        let retro = home_list(&db, "Retro").await;
        let retro_view = default_view(&db, retro).await;

        assert_eq!((retro, retro_view), (sprint, sprint_view));
        assert_eq!(places.get(retro, retro_view), None);
        assert_eq!(PlaceStore::open(dir.path()).get(retro, retro_view), None);
    }

    #[tokio::test]
    async fn a_deleted_list_drops_out_of_the_expanded_spaces_and_the_closed_tabs() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let places = PlaceStore::open(dir.path());
        let nw = space(&db, NW).await;
        let epics = epics(&db).await;
        nav.set_expanded(&db, vec![nw, epics]).await.unwrap();
        let opened = nav.new_tab(&db, Some(epics), None, false).await.unwrap();
        nav.close_tab(&db, opened.tabs[1].id).await.unwrap();
        list_delete(&db, epics).await.unwrap();

        forget_deleted(&db, &nav, &places).await;

        let reopened = NavStore::open(dir.path());
        assert_eq!(reopened.current(&db).await.unwrap().expanded, [nw]);
        let after = reopened.reopen_tab(&db).await.unwrap();
        assert_eq!(after.tabs.len(), 1);
    }

    #[tokio::test]
    async fn a_closed_tab_on_a_deleted_view_is_not_reopened_at_a_view_that_took_its_id() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let places = PlaceStore::open(dir.path());
        let nw = space(&db, NW).await;
        let roadmap = newest_view(&db, "Roadmap").await;
        let opened = nav
            .new_tab(&db, Some(nw), Some(roadmap.id), false)
            .await
            .unwrap();
        nav.close_tab(&db, opened.tabs[1].id).await.unwrap();
        view_delete(&db, roadmap.id).await.unwrap();
        forget_deleted(&db, &nav, &places).await;
        let reused = newest_view(&db, "Backlog").await;

        let after = nav.reopen_tab(&db).await.unwrap();

        assert_eq!(reused.id, roadmap.id);
        assert_eq!(after.tabs.len(), 1);
    }
}

async fn list_in(db: &Db, space: i64, name: &'static str) -> i64 {
    id_where(db, format!("name = '{name}' AND parent_id = {space}")).await
}

async fn home_list(db: &Db, name: &str) -> i64 {
    let viewer = Viewer {
        me: None,
        time_zone: None,
        now: Utc::now(),
    };
    let everything = everything(db).await;
    list_create(db, viewer, everything, name.into(), None)
        .await
        .unwrap()
}

mod stepping_through_lists {
    use super::*;

    async fn walk(nav: &NavStore, db: &Db, step: i64, times: usize) -> Vec<i64> {
        let mut visited = Vec::new();
        for _ in 0..times {
            visited.push(place(&nav.step_list(db, step).await.unwrap()).list_id);
        }
        visited
    }

    async fn nw_section(db: &Db) -> [i64; 4] {
        let nw = space(db, NW).await;
        [
            nw,
            list_in(db, nw, "Current sprint").await,
            list_in(db, nw, "Epics").await,
            list_in(db, nw, "Open bugs").await,
        ]
    }

    #[tokio::test]
    async fn stepping_forward_in_a_space_visits_its_lists_in_order_and_wraps_to_the_space() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let [nw, sprint, epics, bugs] = nw_section(&db).await;
        nav.go(&db, nw, None).await.unwrap();

        let visited = walk(&nav, &db, 1, 5).await;

        assert_eq!(visited, [sprint, epics, bugs, nw, sprint]);
    }

    #[tokio::test]
    async fn stepping_backward_in_a_space_wraps_from_the_space_to_its_last_list() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let [nw, sprint, epics, bugs] = nw_section(&db).await;
        nav.go(&db, nw, None).await.unwrap();

        let visited = walk(&nav, &db, -1, 5).await;

        assert_eq!(visited, [bugs, epics, sprint, nw, bugs]);
    }

    #[tokio::test]
    async fn stepping_never_leaves_the_space() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let section = nw_section(&db).await;
        nav.go(&db, section[2], None).await.unwrap();

        for step in [1, -1] {
            for list_id in walk(&nav, &db, step, 9).await {
                assert!(section.contains(&list_id), "{step}: {list_id}");
            }
        }
    }

    #[tokio::test]
    async fn a_step_opens_the_list_at_the_view_it_showed_last() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let [nw, sprint, ..] = nw_section(&db).await;
        let table = view_named(&db, nw, "Table").await;
        nav.go(&db, nw, Some(table)).await.unwrap();
        nav.go(&db, sprint, None).await.unwrap();

        let current = nav.step_list(&db, -1).await.unwrap();

        assert_eq!(
            place(&current),
            Location {
                list_id: nw,
                view_id: table
            }
        );
    }

    #[tokio::test]
    async fn from_a_home_level_it_steps_among_the_levels_outside_the_spaces() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let everything = everything(&db).await;
        let bookmarks = bookmarks(&db).await;
        let weekly = home_list(&db, "Weekly review").await;
        let viewed = id_where(&db, "kind = 'viewed'").await;
        nav.go(&db, everything, None).await.unwrap();

        let forward = walk(&nav, &db, 1, 5).await;
        let backward = walk(&nav, &db, -1, 5).await;

        assert_eq!(forward, [viewed, bookmarks, weekly, everything, viewed]);
        assert_eq!(
            backward,
            [everything, weekly, bookmarks, viewed, everything]
        );
    }

    #[tokio::test]
    async fn a_home_list_is_stepped_like_the_other_home_levels() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let weekly = home_list(&db, "Weekly review").await;
        nav.go(&db, weekly, None).await.unwrap();

        let next = walk(&nav, &db, 1, 1).await;

        assert_eq!(next, [everything(&db).await]);
    }

    #[tokio::test]
    async fn without_spaces_the_home_levels_still_step() {
        let (dir, db) = bare_lab().await;
        let nav = NavStore::open(dir.path());

        let visited = walk(&nav, &db, 1, 1).await;

        assert_eq!(visited, [id_where(&db, "kind = 'viewed'").await]);
    }
}

mod moving_notifies {
    use super::*;

    fn counted(nav: &NavStore) -> Arc<AtomicUsize> {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        nav.on_move(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));
        count
    }

    #[tokio::test]
    async fn going_to_another_level_notifies_once() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        nav.go(&db, everything(&db).await, None).await.unwrap();
        let count = counted(&nav);

        nav.go(&db, nw, None).await.unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn going_to_another_view_of_the_same_level_notifies() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        nav.go(&db, nw, Some(default_view(&db, nw).await))
            .await
            .unwrap();
        let count = counted(&nav);

        nav.go(&db, nw, Some(view_named(&db, nw, "Board").await))
            .await
            .unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn going_to_the_current_place_does_not_notify() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let at = nav.go(&db, nw, None).await.unwrap();
        let count = counted(&nav);

        nav.go(&db, nw, None).await.unwrap();
        nav.go(&db, nw, at.location.map(|l| l.view_id))
            .await
            .unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn a_failed_go_does_not_notify() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.go(&db, space(&db, NW).await, None).await.unwrap();
        let count = counted(&nav);

        nav.go(&db, 9999, None).await.unwrap_err();

        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn stepping_to_another_level_notifies() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.go(&db, space(&db, NW).await, None).await.unwrap();
        let count = counted(&nav);

        nav.step_list(&db, 1).await.unwrap();
        nav.step_space(&db, 1).await.unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_clone_of_the_store_notifies_the_same_listener() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let count = counted(&nav);

        nav.clone()
            .go(&db, space(&db, NW).await, None)
            .await
            .unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}

mod stepping_through_spaces {
    use super::*;

    async fn stepped(nav: &NavStore, db: &Db, step: i64) -> i64 {
        place(&nav.step_space(db, step).await.unwrap()).list_id
    }

    #[tokio::test]
    async fn stepping_forward_follows_the_sidebar_order_and_wraps() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let order = [
            space(&db, LUM).await,
            space(&db, NW).await,
            space(&db, NWS).await,
        ];
        nav.go(&db, order[0], None).await.unwrap();

        let mut visited = Vec::new();
        for _ in 0..3 {
            visited.push(stepped(&nav, &db, 1).await);
        }

        assert_eq!(visited, [order[1], order[2], order[0]]);
    }

    #[tokio::test]
    async fn stepping_backward_follows_the_sidebar_order_and_wraps() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let order = [
            space(&db, LUM).await,
            space(&db, NW).await,
            space(&db, NWS).await,
        ];
        nav.go(&db, order[0], None).await.unwrap();

        let mut visited = Vec::new();
        for _ in 0..3 {
            visited.push(stepped(&nav, &db, -1).await);
        }

        assert_eq!(visited, [order[2], order[1], order[0]]);
    }

    #[tokio::test]
    async fn from_a_filter_list_it_steps_relative_to_its_space() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let epics = epics(&db).await;
        nav.go(&db, epics, None).await.unwrap();

        let next = stepped(&nav, &db, 1).await;
        nav.go(&db, epics, None).await.unwrap();
        let previous = stepped(&nav, &db, -1).await;

        assert_eq!(next, space(&db, NWS).await);
        assert_eq!(previous, space(&db, LUM).await);
        assert_ne!(next, nw);
    }

    #[tokio::test]
    async fn from_everything_or_home_forward_is_the_first_space_and_backward_the_last() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let first = space(&db, LUM).await;
        let last = space(&db, NWS).await;
        let outside = [everything(&db).await, bookmarks(&db).await];

        for from in outside {
            nav.go(&db, from, None).await.unwrap();
            assert_eq!(stepped(&nav, &db, 1).await, first, "forward from {from}");
            nav.go(&db, from, None).await.unwrap();
            assert_eq!(stepped(&nav, &db, -1).await, last, "backward from {from}");
        }
    }

    #[tokio::test]
    async fn a_step_opens_the_space_at_the_view_it_showed_last() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let lum = space(&db, LUM).await;
        let nw = space(&db, NW).await;
        let table = view_named(&db, nw, "Table").await;
        nav.go(&db, nw, Some(table)).await.unwrap();
        nav.go(&db, lum, None).await.unwrap();

        let current = nav.step_space(&db, 1).await.unwrap();

        assert_eq!(
            place(&current),
            Location {
                list_id: nw,
                view_id: table
            }
        );
    }

    #[tokio::test]
    async fn untracked_spaces_are_skipped() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        track_project(&db, NW.into(), false).await.unwrap();
        let lum = space(&db, LUM).await;
        let nws = space(&db, NWS).await;
        nav.go(&db, lum, None).await.unwrap();

        let first = stepped(&nav, &db, 1).await;
        let second = stepped(&nav, &db, 1).await;

        assert_eq!((first, second), (nws, lum));
    }

    #[tokio::test]
    async fn with_no_tracked_space_the_place_stays() {
        let (dir, db) = bare_lab().await;
        let nav = NavStore::open(dir.path());
        let before = nav.current(&db).await.unwrap();

        let forward = nav.step_space(&db, 1).await.unwrap();
        let backward = nav.step_space(&db, -1).await.unwrap();

        assert_eq!(forward, before);
        assert_eq!(backward, before);
        assert_eq!(place(&before), at_default(&db, everything(&db).await).await);
    }
}

fn tab_ids(nav: &Nav) -> Vec<u32> {
    nav.tabs.iter().map(|t| t.id).collect()
}

fn tab_places(nav: &Nav) -> Vec<Option<Location>> {
    nav.tabs.iter().map(|t| t.location).collect()
}

fn active_place(nav: &Nav) -> Option<Location> {
    nav.tabs
        .iter()
        .find(|t| t.id == nav.active_tab)
        .and_then(|t| t.location)
}

/// Tabs at Everything, Website relaunch and Northwind support, in that order, the last one active.
async fn three_tabs(nav: &NavStore, db: &Db) -> (Nav, [Location; 3]) {
    let places = [
        at_default(db, everything(db).await).await,
        at_default(db, space(db, NW).await).await,
        at_default(db, space(db, NWS).await).await,
    ];
    nav.new_tab(db, Some(places[1].list_id), None, true)
        .await
        .unwrap();
    let current = nav
        .new_tab(db, Some(places[2].list_id), None, true)
        .await
        .unwrap();
    (current, places)
}

mod tabs_at_the_start {
    use super::*;

    #[tokio::test]
    async fn a_fresh_store_has_one_tab_at_the_starting_place() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());

        let current = nav.current(&db).await.unwrap();

        let start = at_default(&db, everything(&db).await).await;
        assert_eq!(
            current.tabs,
            [Tab {
                id: current.active_tab,
                location: Some(start)
            }]
        );
        assert_eq!(nav.tab_count(), 1);
        assert_eq!(nav.active_tab(), current.active_tab);
    }

    #[tokio::test]
    async fn a_file_from_before_tabs_loads_as_one_tab_at_its_place() {
        let (dir, db) = lab().await;
        let nw = space(&db, NW).await;
        let board = view_named(&db, nw, "Board").await;
        std::fs::write(
            dir.path().join("nav.json"),
            serde_json::json!({
                "location": { "listId": nw, "viewId": board },
                "lastViews": { nw.to_string(): board },
                "expanded": [nw],
            })
            .to_string(),
        )
        .unwrap();

        let nav = NavStore::open(dir.path());
        let current = nav.current(&db).await.unwrap();

        let at = Location {
            list_id: nw,
            view_id: board,
        };
        assert_eq!(
            current.tabs,
            [Tab {
                id: current.active_tab,
                location: Some(at)
            }]
        );
        assert_eq!(current.location, Some(at));
        assert_eq!(current.expanded, [nw]);
    }

    #[tokio::test]
    async fn the_tabs_and_the_active_one_survive_a_restart() {
        let (dir, db) = lab().await;
        let before = {
            let nav = NavStore::open(dir.path());
            three_tabs(&nav, &db).await;
            let first = nav.current(&db).await.unwrap().tabs[0].id;
            nav.activate_tab(&db, first).await.unwrap()
        };

        let reopened = NavStore::open(dir.path());

        assert_eq!(before.tabs.len(), 3);
        assert_eq!(reopened.current(&db).await.unwrap(), before);
    }
}

mod opening_tabs {
    use super::*;

    #[tokio::test]
    async fn a_level_opens_in_a_new_tab_after_the_active_one_at_its_default_view() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let first = nav.current(&db).await.unwrap().active_tab;
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        let with_nw = nav.new_tab(&db, Some(nw), None, false).await.unwrap();
        let nw_tab = with_nw.tabs[1].id;

        let current = nav.new_tab(&db, Some(nws), None, false).await.unwrap();

        let nws_tab = current.tabs[1].id;
        assert_eq!(tab_ids(&current), [first, nws_tab, nw_tab]);
        assert_eq!(
            tab_places(&current)[1..],
            [
                Some(at_default(&db, nws).await),
                Some(at_default(&db, nw).await)
            ]
        );
    }

    #[tokio::test]
    async fn a_level_opens_in_a_new_tab_at_the_view_it_showed_last() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let board = view_named(&db, nw, "Board").await;
        nav.go(&db, nw, Some(board)).await.unwrap();
        nav.go(&db, everything(&db).await, None).await.unwrap();

        let current = nav.new_tab(&db, Some(nw), None, false).await.unwrap();

        assert_eq!(
            current.tabs[1].location,
            Some(Location {
                list_id: nw,
                view_id: board
            })
        );
    }

    #[tokio::test]
    async fn a_requested_view_wins_over_the_last_one() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let table = view_named(&db, nw, "Table").await;
        nav.go(&db, nw, Some(view_named(&db, nw, "Board").await))
            .await
            .unwrap();

        let current = nav
            .new_tab(&db, Some(nw), Some(table), false)
            .await
            .unwrap();

        assert_eq!(
            current.tabs[1].location,
            Some(Location {
                list_id: nw,
                view_id: table
            })
        );
    }

    #[tokio::test]
    async fn without_a_level_the_new_tab_copies_the_active_place() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let at = nav
            .go(&db, nw, Some(view_named(&db, nw, "Table").await))
            .await
            .unwrap()
            .location;

        let current = nav.new_tab(&db, None, None, false).await.unwrap();

        assert_eq!(tab_places(&current), [at, at]);
    }

    #[tokio::test]
    async fn a_background_tab_keeps_the_place_and_the_active_tab() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let before = nav.current(&db).await.unwrap();

        let current = nav
            .new_tab(&db, Some(space(&db, NW).await), None, false)
            .await
            .unwrap();

        assert_eq!(current.location, before.location);
        assert_eq!(current.active_tab, before.active_tab);
        assert_eq!(current.tabs.len(), 2);
    }

    #[tokio::test]
    async fn an_activated_tab_moves_the_place_and_becomes_active() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;

        let current = nav.new_tab(&db, Some(nw), None, true).await.unwrap();

        assert_eq!(current.active_tab, current.tabs[1].id);
        assert_eq!(place(&current), at_default(&db, nw).await);
        assert_eq!(nav.active_tab(), current.active_tab);
    }

    #[tokio::test]
    async fn an_issue_opened_in_a_new_tab_leaves_the_old_tab_untouched() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        nav.go(&db, nw, None).await.unwrap();
        nav.set_issue(&db, Some("A".to_string())).await.unwrap();
        let old = nav.current(&db).await.unwrap();

        nav.new_tab(&db, Some(nws), None, true).await.unwrap();
        let opened = nav
            .open_issue(&db, nws, None, "B".to_string())
            .await
            .unwrap();
        let back_on_old = nav.activate_tab(&db, old.active_tab).await.unwrap();

        assert_ne!(opened.active_tab, old.active_tab);
        assert_eq!(opened.issue, Some("B".to_string()));
        assert_eq!(place(&opened), at_default(&db, nws).await);
        assert_eq!(back_on_old.active_tab, old.active_tab);
        assert_eq!(back_on_old.location, old.location);
        assert_eq!(back_on_old.issue, Some("A".to_string()));
        assert_eq!(back_on_old.can_back, old.can_back);
        assert_eq!(back_on_old.can_forward, old.can_forward);
    }

    #[tokio::test]
    async fn every_tab_gets_its_own_id() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;

        let mut ids = tab_ids(&current);
        ids.sort();
        ids.dedup();

        assert_eq!(ids.len(), 3);
        assert_eq!(nav.tab_count(), 3);
    }
}

mod shown_tabs {
    use super::*;

    fn shown_tab(active: bool, location: Location, issue: Option<&str>) -> ShownTab {
        ShownTab {
            active,
            location: Some(location),
            issue: issue.map(str::to_string),
        }
    }

    #[tokio::test]
    async fn a_fresh_store_shows_one_active_tab_at_its_place_without_an_issue() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());

        let shown = nav.shown(&db).await.unwrap();

        let start = at_default(&db, everything(&db).await).await;
        assert_eq!(shown, [shown_tab(true, start, None)]);
    }

    #[tokio::test]
    async fn a_preview_is_the_issue_the_tab_shows() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());

        nav.set_preview(Some("A".to_string())).await.unwrap();

        let shown = nav.shown(&db).await.unwrap();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].issue, Some("A".to_string()));
    }

    #[tokio::test]
    async fn the_issue_view_wins_over_the_preview() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.set_preview(Some("A".to_string())).await.unwrap();

        nav.set_issue(&db, Some("B".to_string())).await.unwrap();

        assert_eq!(
            nav.shown(&db).await.unwrap()[0].issue,
            Some("B".to_string())
        );
    }

    #[tokio::test]
    async fn clearing_the_preview_shows_no_issue() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.set_preview(Some("A".to_string())).await.unwrap();

        nav.set_preview(None).await.unwrap();

        assert_eq!(nav.shown(&db).await.unwrap()[0].issue, None);
    }

    #[tokio::test]
    async fn going_to_another_level_clears_the_preview() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.set_preview(Some("A".to_string())).await.unwrap();

        nav.go(&db, space(&db, NW).await, None).await.unwrap();

        assert_eq!(nav.shown(&db).await.unwrap()[0].issue, None);
    }

    #[tokio::test]
    async fn opening_an_issue_elsewhere_replaces_the_preview_with_that_issue() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.set_preview(Some("A".to_string())).await.unwrap();

        nav.open_issue(&db, space(&db, NW).await, None, "B".to_string())
            .await
            .unwrap();

        assert_eq!(
            nav.shown(&db).await.unwrap()[0].issue,
            Some("B".to_string())
        );
    }

    #[tokio::test]
    async fn every_tab_is_listed_in_strip_order_with_its_own_issue() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.set_preview(Some("A".to_string())).await.unwrap();
        let start = at_default(&db, everything(&db).await).await;
        let nw = at_default(&db, space(&db, NW).await).await;

        nav.new_tab(&db, Some(nw.list_id), None, true)
            .await
            .unwrap();

        assert_eq!(
            nav.shown(&db).await.unwrap(),
            [
                shown_tab(false, start, Some("A")),
                shown_tab(true, nw, None)
            ]
        );
    }

    #[tokio::test]
    async fn a_preview_adds_no_history_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let before = nav.current(&db).await.unwrap();

        nav.set_preview(Some("A".to_string())).await.unwrap();
        nav.set_preview(Some("B".to_string())).await.unwrap();

        let after = nav.current(&db).await.unwrap();
        assert_eq!(after.can_back, before.can_back);
        assert_eq!(after.can_forward, before.can_forward);
        assert_eq!(after.location, before.location);
    }
}

mod switching_tabs {
    use super::*;

    #[tokio::test]
    async fn activating_a_tab_shows_its_place() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;

        let back = nav.activate_tab(&db, current.tabs[0].id).await.unwrap();

        assert_eq!(back.active_tab, current.tabs[0].id);
        assert_eq!(place(&back), places[0]);
        assert_eq!(tab_places(&back), places.map(Some));
    }

    #[tokio::test]
    async fn activating_an_unknown_tab_changes_nothing() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;

        let after = nav.activate_tab(&db, 9999).await.unwrap();

        assert_eq!(after, current);
    }

    #[tokio::test]
    async fn going_somewhere_changes_only_the_active_tabs_place() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let nw = places[1].list_id;
        nav.activate_tab(&db, current.tabs[1].id).await.unwrap();

        let after = nav.go(&db, bookmarks(&db).await, None).await.unwrap();

        let moved = at_default(&db, bookmarks(&db).await).await;
        assert_eq!(
            tab_places(&after),
            [Some(places[0]), Some(moved), Some(places[2])]
        );
        assert_eq!(place(&after), moved);
        assert_ne!(moved.list_id, nw);
    }

    #[tokio::test]
    async fn activating_a_tab_at_another_place_notifies() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        nav.on_move(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));

        nav.activate_tab(&db, current.tabs[0].id).await.unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn activating_the_active_tab_does_not_notify() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        nav.on_move(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));

        nav.activate_tab(&db, current.active_tab).await.unwrap();

        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn stepping_forward_wraps_from_the_last_tab_to_the_first() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);

        let mut visited = Vec::new();
        for _ in 0..3 {
            visited.push(nav.step_tab(&db, 1).await.unwrap().active_tab);
        }

        assert_eq!(visited, [ids[0], ids[1], ids[2]]);
    }

    #[tokio::test]
    async fn stepping_backward_wraps_from_the_first_tab_to_the_last() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);
        nav.activate_tab(&db, ids[0]).await.unwrap();

        let mut visited = Vec::new();
        for _ in 0..3 {
            visited.push(nav.step_tab(&db, -1).await.unwrap().active_tab);
        }

        assert_eq!(visited, [ids[2], ids[1], ids[0]]);
    }

    #[tokio::test]
    async fn stepping_with_one_tab_stays_put() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let before = nav.current(&db).await.unwrap();

        assert_eq!(nav.step_tab(&db, 1).await.unwrap(), before);
        assert_eq!(nav.step_tab(&db, -1).await.unwrap(), before);
    }
}

mod closing_tabs {
    use super::*;

    #[tokio::test]
    async fn the_last_tab_cannot_be_closed() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let before = nav.current(&db).await.unwrap();

        let after = nav.close_tab(&db, before.active_tab).await.unwrap();

        assert_eq!(after, before);
    }

    #[tokio::test]
    async fn closing_the_active_tab_shows_its_right_neighbor() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);
        nav.activate_tab(&db, ids[1]).await.unwrap();

        let after = nav.close_tab(&db, ids[1]).await.unwrap();

        assert_eq!(tab_ids(&after), [ids[0], ids[2]]);
        assert_eq!(after.active_tab, ids[2]);
        assert_eq!(place(&after), places[2]);
    }

    #[tokio::test]
    async fn closing_the_active_last_tab_shows_its_left_neighbor() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);

        let after = nav.close_tab(&db, ids[2]).await.unwrap();

        assert_eq!(tab_ids(&after), [ids[0], ids[1]]);
        assert_eq!(after.active_tab, ids[1]);
        assert_eq!(place(&after), places[1]);
    }

    #[tokio::test]
    async fn closing_a_background_tab_keeps_the_place_and_notifies_nobody() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        nav.on_move(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));

        let after = nav.close_tab(&db, ids[0]).await.unwrap();

        assert_eq!(tab_ids(&after), [ids[1], ids[2]]);
        assert_eq!(after.active_tab, ids[2]);
        assert_eq!(place(&after), places[2]);
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn closing_an_unknown_tab_changes_nothing() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;

        let after = nav.close_tab(&db, 9999).await.unwrap();

        assert_eq!(after, current);
    }
}

mod reopening_tabs {
    use super::*;

    #[tokio::test]
    async fn the_last_closed_place_comes_back_as_the_active_tab() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);
        nav.close_tab(&db, ids[1]).await.unwrap();

        let after = nav.reopen_tab(&db).await.unwrap();

        assert_eq!(after.tabs.len(), 3);
        assert_eq!(place(&after), places[1]);
        assert_eq!(active_place(&after), Some(places[1]));
        assert!(!ids.contains(&after.active_tab));
    }

    #[tokio::test]
    async fn closed_tabs_come_back_newest_first() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);
        nav.close_tab(&db, ids[1]).await.unwrap();
        nav.close_tab(&db, ids[2]).await.unwrap();

        let first = nav.reopen_tab(&db).await.unwrap();
        let second = nav.reopen_tab(&db).await.unwrap();

        assert_eq!(place(&first), places[2]);
        assert_eq!(place(&second), places[1]);
        assert_eq!(second.tabs.len(), 3);
    }

    #[tokio::test]
    async fn with_nothing_closed_nothing_opens() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let before = nav.current(&db).await.unwrap();

        assert_eq!(nav.reopen_tab(&db).await.unwrap(), before);
    }

    #[tokio::test]
    async fn only_the_last_ten_closed_tabs_are_kept() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let mut current = nav.current(&db).await.unwrap();
        for _ in 0..12 {
            current = nav.new_tab(&db, Some(nw), None, false).await.unwrap();
        }
        let first = current.active_tab;
        for tab in current.tabs.iter().filter(|t| t.id != first) {
            nav.close_tab(&db, tab.id).await.unwrap();
        }
        assert_eq!(nav.tab_count(), 1);

        for _ in 0..15 {
            nav.reopen_tab(&db).await.unwrap();
        }

        assert_eq!(nav.tab_count(), 11);
    }

    #[tokio::test]
    async fn closed_tabs_survive_a_restart() {
        let (dir, db) = lab().await;
        {
            let nav = NavStore::open(dir.path());
            let (current, _) = three_tabs(&nav, &db).await;
            nav.close_tab(&db, current.tabs[1].id).await.unwrap();
        }

        let reopened = NavStore::open(dir.path());
        let after = reopened.reopen_tab(&db).await.unwrap();

        assert_eq!(place(&after), at_default(&db, space(&db, NW).await).await);
    }
}

mod moving_tabs {
    use super::*;

    #[tokio::test]
    async fn a_tab_moves_before_another_one() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);

        let after = nav.move_tab(&db, ids[2], Some(ids[0])).await.unwrap();

        assert_eq!(tab_ids(&after), [ids[2], ids[0], ids[1]]);
        assert_eq!(after.active_tab, ids[2]);
        assert_eq!(place(&after), places[2]);
    }

    #[tokio::test]
    async fn a_tab_moves_to_the_end_without_a_target() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);

        let after = nav.move_tab(&db, ids[0], None).await.unwrap();

        assert_eq!(tab_ids(&after), [ids[1], ids[2], ids[0]]);
    }

    #[tokio::test]
    async fn moving_an_unknown_tab_changes_nothing() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;

        let after = nav.move_tab(&db, 9999, None).await.unwrap();

        assert_eq!(after, current);
    }
}

mod vanished_tab_places {
    use super::*;

    #[tokio::test]
    async fn a_background_tab_whose_list_was_deleted_shows_everything() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let epics = epics(&db).await;
        nav.new_tab(&db, Some(epics), None, false).await.unwrap();

        list_delete(&db, epics).await.unwrap();

        let current = nav.current(&db).await.unwrap();
        let everything = at_default(&db, everything(&db).await).await;
        assert_eq!(tab_places(&current), [Some(everything), Some(everything)]);
    }

    #[tokio::test]
    async fn a_background_tab_whose_view_was_deleted_shows_the_levels_default() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let board = view_named(&db, nw, "Board").await;
        nav.new_tab(&db, Some(nw), Some(board), false)
            .await
            .unwrap();

        view_delete(&db, board).await.unwrap();

        let current = nav.current(&db).await.unwrap();
        assert_eq!(current.tabs[1].location, Some(at_default(&db, nw).await));
    }
}

mod back_and_forward {
    use super::*;

    fn key(issue: &str) -> Option<String> {
        Some(issue.to_string())
    }

    async fn back(nav: &NavStore, db: &Db) -> Nav {
        nav.travel(db, Direction::Back).await.unwrap()
    }

    async fn forward(nav: &NavStore, db: &Db) -> Nav {
        nav.travel(db, Direction::Forward).await.unwrap()
    }

    fn counted(nav: &NavStore) -> Arc<AtomicUsize> {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        nav.on_move(Box::new(move || {
            seen.fetch_add(1, Ordering::SeqCst);
        }));
        count
    }

    #[tokio::test]
    async fn a_fresh_store_has_nowhere_to_go_and_travelling_changes_nothing() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let before = nav.current(&db).await.unwrap();

        assert!(!before.can_back && !before.can_forward);
        assert_eq!(before.issue, None);
        assert_eq!(back(&nav, &db).await, before);
        assert_eq!(forward(&nav, &db).await, before);
    }

    #[tokio::test]
    async fn back_returns_to_the_place_left_and_forward_returns_again() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let start = at_default(&db, everything(&db).await).await;
        let nw = at_default(&db, space(&db, NW).await).await;
        let nws = at_default(&db, space(&db, NWS).await).await;
        nav.go(&db, nw.list_id, None).await.unwrap();
        nav.go(&db, nws.list_id, None).await.unwrap();

        let places = [
            place(&back(&nav, &db).await),
            place(&back(&nav, &db).await),
            place(&forward(&nav, &db).await),
            place(&forward(&nav, &db).await),
        ];

        assert_eq!(places, [nw, start, nw, nws]);
    }

    #[tokio::test]
    async fn another_view_of_the_same_level_is_a_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let board = view_named(&db, nw, "Board").await;
        nav.go(&db, nw, None).await.unwrap();
        nav.go(&db, nw, Some(board)).await.unwrap();

        let after = back(&nav, &db).await;

        assert_eq!(place(&after), at_default(&db, nw).await);
        assert_eq!(
            place(&forward(&nav, &db).await),
            Location {
                list_id: nw,
                view_id: board
            }
        );
    }

    #[tokio::test]
    async fn going_to_the_current_place_records_no_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        nav.go(&db, nw, None).await.unwrap();

        nav.go(&db, nw, None).await.unwrap();
        let after = back(&nav, &db).await;

        assert_eq!(place(&after), at_default(&db, everything(&db).await).await);
        assert!(!after.can_back);
    }

    #[tokio::test]
    async fn the_flags_follow_where_the_tab_can_go() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;

        let moved = nav.go(&db, nw, None).await.unwrap();
        let went_back = back(&nav, &db).await;
        let went_forward = forward(&nav, &db).await;
        back(&nav, &db).await;
        let branched = nav.go(&db, nws, None).await.unwrap();

        let flags =
            [moved, went_back, went_forward, branched].map(|nav| (nav.can_back, nav.can_forward));
        assert_eq!(
            flags,
            [(true, false), (false, true), (true, false), (true, false)]
        );
    }

    #[tokio::test]
    async fn a_new_step_after_going_back_drops_what_lay_ahead() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        let nws = space(&db, NWS).await;
        nav.go(&db, nw, None).await.unwrap();
        back(&nav, &db).await;
        nav.go(&db, nws, None).await.unwrap();

        let after = forward(&nav, &db).await;

        assert_eq!(place(&after), at_default(&db, nws).await);
    }

    #[tokio::test]
    async fn an_issue_shown_at_a_level_is_a_step_back_and_forward_restore() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let start = at_default(&db, everything(&db).await).await;
        let nw = at_default(&db, space(&db, NW).await).await;
        nav.go(&db, nw.list_id, None).await.unwrap();

        let opened = nav.set_issue(&db, key("NW-1")).await.unwrap();
        let closed = back(&nav, &db).await;
        let earlier = back(&nav, &db).await;
        let again = forward(&nav, &db).await;
        let reopened = forward(&nav, &db).await;

        assert_eq!((place(&opened), opened.issue), (nw, key("NW-1")));
        assert_eq!((place(&closed), closed.issue), (nw, None));
        assert_eq!((place(&earlier), earlier.issue), (start, None));
        assert_eq!((place(&again), again.issue), (nw, None));
        assert_eq!((place(&reopened), reopened.issue), (nw, key("NW-1")));
    }

    #[tokio::test]
    async fn another_issue_is_another_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.go(&db, space(&db, NW).await, None).await.unwrap();
        nav.set_issue(&db, key("NW-1")).await.unwrap();
        nav.set_issue(&db, key("NW-2")).await.unwrap();

        let first = back(&nav, &db).await;
        let second = back(&nav, &db).await;

        assert_eq!(first.issue, key("NW-1"));
        assert_eq!(second.issue, None);
    }

    #[tokio::test]
    async fn the_same_issue_reported_twice_records_one_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;
        nav.go(&db, nw, None).await.unwrap();
        nav.set_issue(&db, key("NW-1")).await.unwrap();
        nav.set_issue(&db, key("NW-1")).await.unwrap();

        let closed = back(&nav, &db).await;
        let earlier = back(&nav, &db).await;

        assert_eq!(
            (place(&closed), closed.issue),
            (at_default(&db, nw).await, None)
        );
        assert_eq!(
            place(&earlier),
            at_default(&db, everything(&db).await).await
        );
        assert!(!earlier.can_back);
    }

    #[tokio::test]
    async fn reporting_no_issue_when_none_is_shown_records_nothing() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());

        let after = nav.set_issue(&db, None).await.unwrap();

        assert!(!after.can_back);
        assert_eq!(after.issue, None);
    }

    #[tokio::test]
    async fn closing_an_issue_is_a_step_back_returns_from() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.go(&db, space(&db, NW).await, None).await.unwrap();
        nav.set_issue(&db, key("NW-1")).await.unwrap();

        let closed = nav.set_issue(&db, None).await.unwrap();
        let reopened = back(&nav, &db).await;

        assert_eq!(closed.issue, None);
        assert_eq!(reopened.issue, key("NW-1"));
    }

    #[tokio::test]
    async fn opening_an_issue_at_another_level_is_one_step_back_and_forward_restore() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let p1 = at_default(&db, everything(&db).await).await;
        let p2 = at_default(&db, space(&db, NW).await).await;
        nav.set_issue(&db, key("A")).await.unwrap();

        let opened = nav
            .open_issue(&db, p2.list_id, None, "B".to_string())
            .await
            .unwrap();
        nav.set_issue(&db, key("B")).await.unwrap();
        let earlier = back(&nav, &db).await;
        let again = forward(&nav, &db).await;

        assert_eq!((place(&opened), opened.issue), (p2, key("B")));
        assert_eq!((place(&earlier), earlier.issue.clone()), (p1, key("A")));
        assert!(earlier.can_forward);
        assert_eq!((place(&again), again.issue), (p2, key("B")));
    }

    #[tokio::test]
    async fn opening_another_issue_at_the_same_place_is_one_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let p1 = at_default(&db, everything(&db).await).await;
        nav.set_issue(&db, key("A")).await.unwrap();

        nav.open_issue(&db, p1.list_id, None, "B".to_string())
            .await
            .unwrap();
        nav.set_issue(&db, key("B")).await.unwrap();
        let earlier = back(&nav, &db).await;

        assert_eq!((place(&earlier), earlier.issue), (p1, key("A")));
    }

    #[tokio::test]
    async fn opening_the_issue_already_shown_records_no_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let p1 = at_default(&db, everything(&db).await).await;
        let before = nav.set_issue(&db, key("A")).await.unwrap();

        let after = nav
            .open_issue(&db, p1.list_id, None, "A".to_string())
            .await
            .unwrap();

        assert_eq!(after.can_back, before.can_back);
        assert_eq!((place(&after), after.issue), (p1, key("A")));
    }

    #[tokio::test]
    async fn going_to_another_level_closes_the_issue_and_back_reopens_it() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = at_default(&db, space(&db, NW).await).await;
        nav.go(&db, nw.list_id, None).await.unwrap();
        nav.set_issue(&db, key("NW-1")).await.unwrap();

        let elsewhere = nav.go(&db, space(&db, NWS).await, None).await.unwrap();
        let returned = back(&nav, &db).await;

        assert_eq!(elsewhere.issue, None);
        assert_eq!((place(&returned), returned.issue), (nw, key("NW-1")));
    }

    #[tokio::test]
    async fn travelling_notifies_when_the_place_changes_but_an_issue_step_does_not() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        nav.go(&db, space(&db, NW).await, None).await.unwrap();
        let count = counted(&nav);

        nav.set_issue(&db, key("NW-1")).await.unwrap();
        back(&nav, &db).await;
        assert_eq!(count.load(Ordering::SeqCst), 0);

        back(&nav, &db).await;
        forward(&nav, &db).await;
        assert_eq!(count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_step_to_a_deleted_list_is_skipped() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let epics = epics(&db).await;
        let nw = at_default(&db, space(&db, NW).await).await;
        nav.go(&db, epics, None).await.unwrap();
        nav.go(&db, nw.list_id, None).await.unwrap();
        list_delete(&db, epics).await.unwrap();

        let skipped = back(&nav, &db).await;
        let ahead = forward(&nav, &db).await;

        assert_eq!(
            place(&skipped),
            at_default(&db, everything(&db).await).await
        );
        assert_eq!(place(&ahead), nw);
    }

    #[tokio::test]
    async fn switching_tabs_records_no_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;
        assert!(!current.can_back && !current.can_forward);

        for id in tab_ids(&current) {
            let shown = nav.activate_tab(&db, id).await.unwrap();
            assert!(!shown.can_back && !shown.can_forward, "tab {id}");
        }
        let stepped = nav.step_tab(&db, 1).await.unwrap();
        assert!(!stepped.can_back && !stepped.can_forward);
    }

    #[tokio::test]
    async fn a_background_tab_and_a_reopened_tab_record_no_step() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let nw = space(&db, NW).await;

        let background = nav.new_tab(&db, Some(nw), None, false).await.unwrap();
        let closed = nav.close_tab(&db, background.tabs[1].id).await.unwrap();
        let reopened = nav.reopen_tab(&db).await.unwrap();

        assert!(!background.can_back);
        assert!(!closed.can_back);
        assert!(!reopened.can_back);
    }

    #[tokio::test]
    async fn each_tab_has_its_own_history() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, places) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);
        nav.activate_tab(&db, ids[1]).await.unwrap();
        nav.go(&db, bookmarks(&db).await, None).await.unwrap();

        let other = nav.activate_tab(&db, ids[2]).await.unwrap();
        let first = nav.activate_tab(&db, ids[0]).await.unwrap();
        let own = nav.activate_tab(&db, ids[1]).await.unwrap();
        let after = back(&nav, &db).await;

        assert!(!other.can_back);
        assert!(!first.can_back);
        assert!(own.can_back);
        assert_eq!(after.active_tab, ids[1]);
        assert_eq!(place(&after), places[1]);
        assert_eq!(tab_places(&after), places.map(Some));
    }

    #[tokio::test]
    async fn each_tab_keeps_its_own_issue() {
        let (dir, db) = lab().await;
        let nav = NavStore::open(dir.path());
        let (current, _) = three_tabs(&nav, &db).await;
        let ids = tab_ids(&current);
        nav.activate_tab(&db, ids[1]).await.unwrap();
        nav.set_issue(&db, key("NW-1")).await.unwrap();

        let other = nav.activate_tab(&db, ids[2]).await.unwrap();
        let own = nav.activate_tab(&db, ids[1]).await.unwrap();

        assert_eq!(other.issue, None);
        assert_eq!(own.issue, key("NW-1"));
    }

    #[tokio::test]
    async fn the_history_and_the_issue_survive_a_restart() {
        let (dir, db) = lab().await;
        let nw = at_default(&db, space(&db, NW).await).await;
        let nws = at_default(&db, space(&db, NWS).await).await;
        {
            let nav = NavStore::open(dir.path());
            nav.go(&db, nw.list_id, None).await.unwrap();
            nav.go(&db, nws.list_id, None).await.unwrap();
            nav.set_issue(&db, key("NWS-4")).await.unwrap();
            back(&nav, &db).await;
        }

        let reopened = NavStore::open(dir.path());
        let current = reopened.current(&db).await.unwrap();
        let closed = back(&reopened, &db).await;
        let ahead = forward(&reopened, &db).await;

        assert_eq!((current.can_back, current.can_forward), (true, true));
        assert_eq!((place(&current), current.issue), (nws, None));
        assert_eq!(place(&closed), nw);
        assert_eq!((place(&ahead), ahead.issue), (nws, None));
    }

    #[tokio::test]
    async fn an_issue_survives_a_restart() {
        let (dir, db) = lab().await;
        {
            let nav = NavStore::open(dir.path());
            nav.set_issue(&db, key("NW-1")).await.unwrap();
        }

        let reopened = NavStore::open(dir.path());

        assert_eq!(reopened.current(&db).await.unwrap().issue, key("NW-1"));
    }

    #[tokio::test]
    async fn a_file_from_before_history_loads_without_steps_and_records_new_ones() {
        let (dir, db) = lab().await;
        let nw = at_default(&db, space(&db, NW).await).await;
        let nws = at_default(&db, space(&db, NWS).await).await;
        let at = serde_json::json!({ "listId": nw.list_id, "viewId": nw.view_id });
        std::fs::write(
            dir.path().join("nav.json"),
            serde_json::json!({
                "location": at,
                "tabs": [{ "id": 1, "location": at }],
                "activeTab": 1,
                "nextTab": 2,
            })
            .to_string(),
        )
        .unwrap();

        let nav = NavStore::open(dir.path());
        let loaded = nav.current(&db).await.unwrap();
        nav.go(&db, nws.list_id, None).await.unwrap();
        let after = back(&nav, &db).await;

        assert_eq!(place(&loaded), nw);
        assert_eq!(loaded.issue, None);
        assert!(!loaded.can_back && !loaded.can_forward);
        assert_eq!(place(&after), nw);
    }
}
