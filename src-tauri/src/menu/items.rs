//! The app menu as a table: `menus` gives the menu bar for the current place, each item with the command it
//! runs and its key in Tauri's accelerator notation.

use burrow_tauri::menu::{Entry, Item, MenuSpec, Native};

use super::place::Place;
use crate::views::Layout;

/// The palette's own item, which the palette leaves out of its list of the menus.
pub const PALETTE: &str = "page:palette.open";

const LAYOUTS: [(&str, &str, &str, Layout); 3] = [
    (
        "Show as List",
        "page:view.layout.list",
        "CmdOrCtrl+Ctrl+1",
        Layout::List,
    ),
    (
        "Show as Board",
        "page:view.layout.board",
        "CmdOrCtrl+Ctrl+2",
        Layout::Board,
    ),
    (
        "Show as Table",
        "page:view.layout.table",
        "CmdOrCtrl+Ctrl+3",
        Layout::Table,
    ),
];

/// ⌘1–⌘9 open the first nine views; the page's `view.select.<n>` commands run them.
const VIEW_KEYS: usize = 9;

/// The prefix of the Go menu's items for the level's views (`page:view.select.<n>`).
pub const VIEW_ITEM: &str = "page:view.select.";

fn item(label: &str, command: &str, key: &str) -> Entry {
    Item::new(label, command).key(key).into()
}

fn plain(label: &str, command: &str) -> Entry {
    Item::new(label, command).into()
}

/// The menu bar in the Mac order: Taskboard, File, Edit, Go, List, Issue, View, Window, Help. Items of commands
/// the bus doesn't know are left out by the plan.
pub fn menus(place: &Place) -> Vec<MenuSpec> {
    vec![
        app_menu(),
        file_menu(),
        edit_menu(),
        go_menu(place),
        list_menu(place),
        issue_menu(),
        view_menu(place),
        window_menu(),
        help_menu(),
    ]
}

fn app_menu() -> MenuSpec {
    MenuSpec::grouped(
        crate::APP_NAME,
        [
            vec![Native::About.into()],
            vec![item("Settings…", "app:settings", "CmdOrCtrl+,")],
            vec![Native::Services.into()],
            vec![
                Native::Hide.into(),
                Native::HideOthers.into(),
                Native::ShowAll.into(),
            ],
            vec![item("Quit Taskboard", "app:quit", "CmdOrCtrl+Q")],
        ],
    )
}

fn file_menu() -> MenuSpec {
    MenuSpec::grouped(
        "File",
        [
            vec![
                item("New Filter List", "page:list.new", "CmdOrCtrl+N"),
                item("New View", "page:view.new", "CmdOrCtrl+T"),
            ],
            vec![
                item("Refresh", "sync:refresh", "CmdOrCtrl+R"),
                item("Full Sync", "sync:full", "CmdOrCtrl+Shift+R"),
            ],
            // Opens Settings at the Cache group, which asks before it empties the cache.
            vec![plain("Refetch from Jira…", "app:settings:cache")],
            vec![item("Close Tab or Window", "window:close", "CmdOrCtrl+W")],
        ],
    )
}

fn edit_menu() -> MenuSpec {
    MenuSpec::grouped(
        "Edit",
        [
            vec![Native::Undo.into(), Native::Redo.into()],
            vec![
                Native::Cut.into(),
                Native::Copy.into(),
                Native::Paste.into(),
                Native::SelectAll.into(),
            ],
        ],
    )
}

/// The level's first views by name, the shown one checked.
fn view_items(place: &Place) -> Vec<Entry> {
    place
        .views
        .iter()
        .take(VIEW_KEYS)
        .enumerate()
        .map(|(i, (id, name))| {
            Item::new(name, format!("{VIEW_ITEM}{}", i + 1))
                .key(format!("CmdOrCtrl+{}", i + 1))
                .checked(place.view_id == Some(*id))
                .into()
        })
        .collect()
}

fn go_menu(place: &Place) -> MenuSpec {
    MenuSpec::grouped(
        "Go",
        [
            vec![
                item("Command Palette…", PALETTE, "CmdOrCtrl+K"),
                item("Everything", "page:go.everything", "CmdOrCtrl+Shift+E"),
                item("Recently Viewed", "page:go.viewed", "CmdOrCtrl+Y"),
                item("Bookmarks", "page:go.pinned", "CmdOrCtrl+Shift+P"),
                item("Notifications", "page:inbox.toggle", "CmdOrCtrl+Shift+U"),
            ],
            vec![
                item("Back", "page:history.back", "CmdOrCtrl+BracketLeft"),
                item("Forward", "page:history.forward", "CmdOrCtrl+BracketRight"),
                item("Previous Space", "nav:previousSpace", "CmdOrCtrl+Alt+Up"),
                item("Next Space", "nav:nextSpace", "CmdOrCtrl+Alt+Down"),
                item(
                    "Previous List",
                    "nav:previousList",
                    "CmdOrCtrl+Alt+BracketLeft",
                ),
                item("Next List", "nav:nextList", "CmdOrCtrl+Alt+BracketRight"),
                item("Previous View", "page:view.previous", "Ctrl+Shift+Tab"),
                item("Next View", "page:view.next", "Ctrl+Tab"),
            ],
            view_items(place),
        ],
    )
}

/// The layouts come last: changing a view's layout is rare.
fn list_menu(place: &Place) -> MenuSpec {
    let layouts = LAYOUTS.iter().map(|(label, command, key, layout)| {
        Item::new(*label, *command)
            .key(*key)
            .checked(place.layout == Some(*layout))
            .into()
    });
    MenuSpec::grouped(
        "List",
        [
            vec![
                item("Group and Sort…", "page:toolbar.group", "CmdOrCtrl+Alt+G"),
                item("Columns…", "page:toolbar.columns", "CmdOrCtrl+Alt+C"),
                item("Edit Filter…", "page:toolbar.filter", "CmdOrCtrl+Alt+F"),
                item("Only My Issues", "page:toolbar.me", "CmdOrCtrl+Shift+M"),
                plain("Me Mode Options…", "page:toolbar.meOptions"),
                item("Filter This View", "page:toolbar.search", "CmdOrCtrl+F"),
                item("Save View", "page:view.save", "CmdOrCtrl+S"),
                plain("Revert View", "page:view.revert"),
            ],
            layouts.collect(),
        ],
    )
}

fn issue_menu() -> MenuSpec {
    MenuSpec::new(
        "Issue",
        [
            plain("Open", "page:issue.open"),
            item(
                "Open in New Tab",
                "page:issue.openInNewTab",
                "CmdOrCtrl+Shift+Enter",
            ),
            plain("Open or Close Preview", "page:issue.togglePeek"),
            plain("Open Epic", "page:issue.openEpic"),
            item("Open in Jira", "page:issue.openInJira", "CmdOrCtrl+Enter"),
            plain("Copy Key", "page:issue.copyKey"),
            item("Copy Link", "page:issue.copyUrl", "CmdOrCtrl+Shift+C"),
            item(
                "Copy Taskboard Link",
                "page:issue.copyAppLink",
                "CmdOrCtrl+Alt+Shift+C",
            ),
            plain("Add or Remove Bookmark", "page:issue.togglePin"),
            plain("Mark as Read or Unread", "page:issue.markSeen"),
            plain("Assign to Me or Unassign", "page:issue.toggleMine"),
            plain("Change Status…", "page:issue.changeStatus"),
            plain("Assign To…", "page:issue.assignTo"),
            plain("Change Priority…", "page:issue.changePriority"),
            item("Rename…", "page:issue.rename", "F2"),
            plain("Comment…", "page:issue.comment"),
            plain("Link Issue…", "page:issue.linkIssue"),
            plain("Add Web Link…", "page:issue.addWebLink"),
        ],
    )
}

/// The window's appearance only; what the page shows lives in Go, List and Issue. Its items stay together,
/// above Enter Full Screen.
fn view_menu(place: &Place) -> MenuSpec {
    MenuSpec::grouped(
        "View",
        [
            vec![
                item(
                    "Toggle Sidebar",
                    "view:toggleSidebar",
                    "CmdOrCtrl+Backslash",
                ),
                Item::new("Show Bookmarks Bar", "view:toggleBookmarksBar")
                    .key("CmdOrCtrl+Shift+B")
                    .checked(place.bookmarks_bar)
                    .into(),
                item("Reload", "app:reload", "CmdOrCtrl+Alt+R"),
            ],
            vec![Native::Fullscreen.into()],
        ],
    )
}

/// The main window's tabs (ADR 0050), between macOS's Minimize/Zoom and Bring All to Front.
fn window_menu() -> MenuSpec {
    MenuSpec::grouped(
        "Window",
        [
            vec![Native::Minimize.into(), Native::Maximize.into()],
            vec![
                item("New Tab", "nav:newTab", "CmdOrCtrl+Shift+T"),
                item(
                    "Previous Tab",
                    "nav:previousTab",
                    "CmdOrCtrl+Shift+BracketLeft",
                ),
                item("Next Tab", "nav:nextTab", "CmdOrCtrl+Shift+BracketRight"),
                item("Reopen Closed Tab", "nav:reopenTab", "CmdOrCtrl+Alt+T"),
            ],
            vec![Native::BringAllToFront.into()],
        ],
    )
}

fn help_menu() -> MenuSpec {
    MenuSpec::new(
        "Help",
        [
            plain("Open Log Folder", "app:logs"),
            plain("Show Data Folder", "app:data"),
        ],
    )
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::bus::Bus;
    use burrow_core::bus::CommandStatus;
    use burrow_tauri::menu::{KeyOverrides, Plan, PlanOptions, PlannedEntry, plan, plan_with};

    /// Every command is known, enabled and unchecked, except the ones listed.
    #[derive(Default)]
    struct Status {
        unknown: &'static [&'static str],
        disabled: &'static [&'static str],
    }

    impl CommandStatus for Status {
        fn knows(&self, id: &str) -> bool {
            !self.unknown.contains(&id)
        }

        fn is_enabled(&self, id: &str) -> bool {
            self.knows(id) && !self.disabled.contains(&id)
        }

        fn is_checked(&self, _id: &str) -> bool {
            false
        }
    }

    fn registered() -> Bus {
        let mut bus = crate::bus::new();
        crate::bus::register(&mut bus);
        crate::nav::commands::register(&mut bus);
        crate::notify::commands::register(&mut bus);
        bus
    }

    fn plan_for(place: &Place) -> Plan {
        plan(&menus(place), &Status::default(), &KeyOverrides::new())
    }

    fn plan_with_status(status: &Status) -> Plan {
        plan(&menus(&Place::default()), status, &KeyOverrides::new())
    }

    fn paused_plan_for(place: &Place) -> Plan {
        plan_with(
            &menus(place),
            &Status::default(),
            &KeyOverrides::new(),
            PlanOptions { keys_paused: true },
        )
    }

    fn place_with_views(names: &[&str], shown: Option<i64>) -> Place {
        Place {
            views: names
                .iter()
                .enumerate()
                .map(|(i, name)| (i as i64 + 1, name.to_string()))
                .collect(),
            view_id: shown,
            ..Place::default()
        }
    }

    fn titles(plan: &Plan) -> Vec<&str> {
        plan.menus.iter().map(|menu| menu.title.as_str()).collect()
    }

    /// A menu's lines: item labels, `-` for a separator, the name of a native item.
    fn lines(plan: &Plan, menu: &str) -> Vec<String> {
        let menu = plan.menus.iter().find(|m| m.title == menu).unwrap();
        menu.entries
            .iter()
            .map(|entry| match entry {
                PlannedEntry::Item(item) => item.label.clone(),
                PlannedEntry::Separator => "-".into(),
                PlannedEntry::Native(native, _) => format!("{native:?}"),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn accelerators(plan: &Plan) -> Vec<(&str, Option<&str>)> {
        plan.items()
            .map(|(_, item)| (item.command.as_str(), item.accelerator.as_deref()))
            .collect()
    }

    #[test]
    fn the_menus_come_in_the_mac_order() {
        assert_eq!(
            titles(&plan_for(&Place::default())),
            [
                crate::APP_NAME,
                "File",
                "Edit",
                "Go",
                "List",
                "Issue",
                "View",
                "Window",
                "Help"
            ]
        );
    }

    #[test]
    #[rustfmt::skip]
    fn each_menu_groups_its_items_and_native_items_in_order() {
        let plan = plan_for(&Place::default());

        for (menu, expected) in [
            (
                crate::APP_NAME,
                vec![
                    "About",
                    "-",
                    "Settings…",
                    "-",
                    "Services",
                    "-",
                    "Hide",
                    "HideOthers",
                    "ShowAll",
                    "-",
                    "Quit Taskboard",
                ],
            ),
            (
                "File",
                vec![
                    "New Filter List",
                    "New View",
                    "-",
                    "Refresh",
                    "Full Sync",
                    "-",
                    "Refetch from Jira…",
                    "-",
                    "Close Tab or Window",
                ],
            ),
            (
                "Edit",
                vec![
                    "Undo",
                    "Redo",
                    "-",
                    "Cut",
                    "Copy",
                    "Paste",
                    "SelectAll",
                ],
            ),
            (
                "Go",
                vec![
                    "Command Palette…",
                    "Everything",
                    "Recently Viewed",
                    "Bookmarks",
                    "Notifications",
                    "-",
                    "Back",
                    "Forward",
                    "Previous Space",
                    "Next Space",
                    "Previous List",
                    "Next List",
                    "Previous View",
                    "Next View",
                ],
            ),
            (
                "List",
                vec![
                    "Group and Sort…",
                    "Columns…",
                    "Edit Filter…",
                    "Only My Issues",
                    "Me Mode Options…",
                    "Filter This View",
                    "Save View",
                    "Revert View",
                    "-",
                    "Show as List",
                    "Show as Board",
                    "Show as Table",
                ],
            ),
            (
                "View",
                vec![
                    "Toggle Sidebar",
                    "Show Bookmarks Bar",
                    "Reload",
                    "-",
                    "Fullscreen",
                ],
            ),
            (
                "Window",
                vec![
                    "Minimize",
                    "Maximize",
                    "-",
                    "New Tab",
                    "Previous Tab",
                    "Next Tab",
                    "Reopen Closed Tab",
                    "-",
                    "BringAllToFront",
                ],
            ),
            ("Help", vec!["Open Log Folder", "Show Data Folder"]),
        ] {
            assert_eq!(lines(&plan, menu), expected, "{menu}");
        }
        assert_eq!(lines(&plan, "Issue").len(), 18);
    }

    #[test]
    #[rustfmt::skip]
    fn every_item_has_its_label_command_and_key_in_menu_order() {
        let plan = plan_for(&Place::default());

        let found: Vec<(&str, &str, Option<&str>)> = plan
            .items()
            .map(|(_, item)| {
                (
                    item.label.as_str(),
                    item.command.as_str(),
                    item.accelerator.as_deref(),
                )
            })
            .collect();

        assert_eq!(
            found,
            [
                ("Settings…", "app:settings", Some("CmdOrCtrl+Comma")),
                ("Quit Taskboard", "app:quit", Some("CmdOrCtrl+Q")),
                ("New Filter List", "page:list.new", Some("CmdOrCtrl+N")),
                ("New View", "page:view.new", Some("CmdOrCtrl+T")),
                ("Refresh", "sync:refresh", Some("CmdOrCtrl+R")),
                ("Full Sync", "sync:full", Some("CmdOrCtrl+Shift+R")),
                ("Refetch from Jira…", "app:settings:cache", None),
                ("Close Tab or Window", "window:close", Some("CmdOrCtrl+W")),
                ("Command Palette…", "page:palette.open", Some("CmdOrCtrl+K")),
                ("Everything", "page:go.everything", Some("CmdOrCtrl+Shift+E")),
                ("Recently Viewed", "page:go.viewed", Some("CmdOrCtrl+Y")),
                ("Bookmarks", "page:go.pinned", Some("CmdOrCtrl+Shift+P")),
                ("Notifications", "page:inbox.toggle", Some("CmdOrCtrl+Shift+U")),
                ("Back", "page:history.back", Some("CmdOrCtrl+BracketLeft")),
                ("Forward", "page:history.forward", Some("CmdOrCtrl+BracketRight")),
                ("Previous Space", "nav:previousSpace", Some("CmdOrCtrl+Alt+ArrowUp")),
                ("Next Space", "nav:nextSpace", Some("CmdOrCtrl+Alt+ArrowDown")),
                ("Previous List", "nav:previousList", Some("CmdOrCtrl+Alt+BracketLeft")),
                ("Next List", "nav:nextList", Some("CmdOrCtrl+Alt+BracketRight")),
                ("Previous View", "page:view.previous", Some("Ctrl+Shift+Tab")),
                ("Next View", "page:view.next", Some("Ctrl+Tab")),
                ("Group and Sort…", "page:toolbar.group", Some("CmdOrCtrl+Alt+G")),
                ("Columns…", "page:toolbar.columns", Some("CmdOrCtrl+Alt+C")),
                ("Edit Filter…", "page:toolbar.filter", Some("CmdOrCtrl+Alt+F")),
                ("Only My Issues", "page:toolbar.me", Some("CmdOrCtrl+Shift+M")),
                ("Me Mode Options…", "page:toolbar.meOptions", None),
                ("Filter This View", "page:toolbar.search", Some("CmdOrCtrl+F")),
                ("Save View", "page:view.save", Some("CmdOrCtrl+S")),
                ("Revert View", "page:view.revert", None),
                ("Show as List", "page:view.layout.list", Some("CmdOrCtrl+Ctrl+1")),
                ("Show as Board", "page:view.layout.board", Some("CmdOrCtrl+Ctrl+2")),
                ("Show as Table", "page:view.layout.table", Some("CmdOrCtrl+Ctrl+3")),
                ("Open", "page:issue.open", None),
                ("Open in New Tab", "page:issue.openInNewTab", Some("CmdOrCtrl+Shift+Enter")),
                ("Open or Close Preview", "page:issue.togglePeek", None),
                ("Open Epic", "page:issue.openEpic", None),
                ("Open in Jira", "page:issue.openInJira", Some("CmdOrCtrl+Enter")),
                ("Copy Key", "page:issue.copyKey", None),
                ("Copy Link", "page:issue.copyUrl", Some("CmdOrCtrl+Shift+C")),
                ("Copy Taskboard Link", "page:issue.copyAppLink", Some("CmdOrCtrl+Alt+Shift+C")),
                ("Add or Remove Bookmark", "page:issue.togglePin", None),
                ("Mark as Read or Unread", "page:issue.markSeen", None),
                ("Assign to Me or Unassign", "page:issue.toggleMine", None),
                ("Change Status…", "page:issue.changeStatus", None),
                ("Assign To…", "page:issue.assignTo", None),
                ("Change Priority…", "page:issue.changePriority", None),
                ("Rename…", "page:issue.rename", Some("F2")),
                ("Comment…", "page:issue.comment", None),
                ("Link Issue…", "page:issue.linkIssue", None),
                ("Add Web Link…", "page:issue.addWebLink", None),
                ("Toggle Sidebar", "view:toggleSidebar", Some("CmdOrCtrl+Backslash")),
                ("Show Bookmarks Bar", "view:toggleBookmarksBar", Some("CmdOrCtrl+Shift+B")),
                ("Reload", "app:reload", Some("CmdOrCtrl+Alt+R")),
                ("New Tab", "nav:newTab", Some("CmdOrCtrl+Shift+T")),
                ("Previous Tab", "nav:previousTab", Some("CmdOrCtrl+Shift+BracketLeft")),
                ("Next Tab", "nav:nextTab", Some("CmdOrCtrl+Shift+BracketRight")),
                ("Reopen Closed Tab", "nav:reopenTab", Some("CmdOrCtrl+Alt+T")),
                ("Open Log Folder", "app:logs", None),
                ("Show Data Folder", "app:data", None),
            ]
        );
    }

    #[test]
    fn every_menu_item_runs_a_registered_command() {
        let bus = registered();

        for (_, item) in plan_for(&place_with_views(&["Sprint"], Some(1))).items() {
            if item.command == "app:reload" && !cfg!(debug_assertions) {
                continue;
            }
            assert!(bus.knows(&item.command), "{}", item.command);
        }
    }

    #[test]
    fn reload_is_registered_only_in_debug_builds() {
        assert_eq!(registered().knows("app:reload"), cfg!(debug_assertions));
    }

    #[test]
    fn refetch_from_jira_opens_the_settings_cache_page_without_a_key() {
        let bus = registered();
        let plan = plan_for(&Place::default());

        let item = plan.item("app:settings:cache").unwrap();

        assert_eq!(item.label, "Refetch from Jira…");
        assert_eq!(item.accelerator, None);
        let info = bus.info(&item.command).unwrap();
        assert_eq!(info.title, "Settings Page");
        assert!(info.hidden);
    }

    #[test]
    fn no_item_binds_a_plain_letter_or_the_copy_key() {
        let place = place_with_views(&["Sprint", "Backlog"], Some(1));
        let plan = plan_for(&place);

        for (_, item) in plan.items() {
            let Some(accelerator) = &item.accelerator else {
                continue;
            };
            assert_ne!(accelerator, "CmdOrCtrl+C", "{}", item.command);
            let (modifiers, key) = accelerator.rsplit_once('+').unwrap_or(("", accelerator));
            let plain_letter = modifiers.is_empty()
                && key.len() == 1
                && key.chars().all(|c| c.is_ascii_alphabetic());
            assert!(!plain_letter, "{}", item.command);
        }
        assert_eq!(plan.item("page:issue.copyKey").unwrap().accelerator, None);
    }

    #[test]
    fn no_two_items_share_an_accelerator() {
        let names = ["A", "B", "C", "D", "E", "F", "G", "H", "I"];
        let plan = plan_for(&place_with_views(&names, Some(1)));

        let mut seen = HashSet::new();
        for (command, accelerator) in accelerators(&plan) {
            if let Some(accelerator) = accelerator {
                assert!(seen.insert(accelerator), "{command}: {accelerator}");
            }
        }
    }

    #[test]
    fn the_go_menu_lists_the_levels_views_with_their_digits_and_checks_the_shown_one() {
        let plan = plan_for(&place_with_views(
            &["Sprint", "Backlog", "Roadmap"],
            Some(2),
        ));

        let views: Vec<(&str, &str, Option<&str>, bool, bool)> = plan
            .items()
            .filter(|(_, item)| item.command.starts_with(VIEW_ITEM))
            .map(|(menu, item)| {
                assert_eq!(menu, "Go");
                (
                    item.label.as_str(),
                    item.command.as_str(),
                    item.accelerator.as_deref(),
                    item.check,
                    item.checked,
                )
            })
            .collect();

        assert_eq!(
            views,
            [
                (
                    "Sprint",
                    "page:view.select.1",
                    Some("CmdOrCtrl+1"),
                    true,
                    false
                ),
                (
                    "Backlog",
                    "page:view.select.2",
                    Some("CmdOrCtrl+2"),
                    true,
                    true
                ),
                (
                    "Roadmap",
                    "page:view.select.3",
                    Some("CmdOrCtrl+3"),
                    true,
                    false
                ),
            ]
        );
    }

    #[test]
    fn at_most_nine_views_get_an_item() {
        let names: Vec<String> = (1..=12).map(|n| format!("View {n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let plan = plan_for(&place_with_views(&names, Some(1)));

        let labels: Vec<&str> = plan
            .items()
            .filter(|(_, item)| item.command.starts_with(VIEW_ITEM))
            .map(|(_, item)| item.label.as_str())
            .collect();

        assert_eq!(labels, &names[..9]);
    }

    #[test]
    fn no_view_item_exists_without_views_and_none_is_checked_without_a_shown_view() {
        let no_views = plan_for(&Place::default());
        assert!(
            no_views
                .items()
                .all(|(_, item)| !item.command.starts_with(VIEW_ITEM))
        );

        let none_shown = plan_for(&place_with_views(&["Sprint", "Backlog"], None));
        let checks: Vec<bool> = none_shown
            .items()
            .filter(|(_, item)| item.command.starts_with(VIEW_ITEM))
            .map(|(_, item)| item.checked)
            .collect();
        assert_eq!(checks, [false, false]);
    }

    #[test]
    fn only_the_shown_layouts_item_is_checked() {
        for (layout, shown) in [
            (Layout::List, "page:view.layout.list"),
            (Layout::Board, "page:view.layout.board"),
            (Layout::Table, "page:view.layout.table"),
        ] {
            let plan = plan_for(&Place {
                layout: Some(layout),
                ..Place::default()
            });

            let checked: Vec<&str> = plan
                .items()
                .filter(|(_, item)| item.checked)
                .map(|(_, item)| item.command.as_str())
                .collect();

            assert_eq!(checked, [shown], "{layout:?}");
        }
    }

    #[test]
    fn layout_items_are_check_items_that_are_all_unchecked_without_a_layout() {
        let plan = plan_for(&Place::default());

        let layouts: Vec<(&str, bool, bool)> = plan
            .items()
            .filter(|(_, item)| item.command.starts_with("page:view.layout."))
            .map(|(_, item)| (item.command.as_str(), item.check, item.checked))
            .collect();

        assert_eq!(
            layouts,
            [
                ("page:view.layout.list", true, false),
                ("page:view.layout.board", true, false),
                ("page:view.layout.table", true, false),
            ]
        );
    }

    #[test]
    fn show_bookmarks_bar_is_checked_exactly_while_the_bar_is_shown() {
        for on in [true, false] {
            let plan = plan_for(&Place {
                bookmarks_bar: on,
                ..Place::default()
            });

            let item = plan.item("view:toggleBookmarksBar").unwrap();

            assert!(item.check, "{on}");
            assert_eq!(item.checked, on);
        }
    }

    #[test]
    fn items_of_unknown_commands_are_left_out_without_a_double_separator() {
        let plan = plan_with_status(&Status {
            unknown: &["sync:refresh", "sync:full", "app:logs", "app:data"],
            ..Status::default()
        });

        assert_eq!(
            lines(&plan, "File"),
            [
                "New Filter List",
                "New View",
                "-",
                "Refetch from Jira…",
                "-",
                "Close Tab or Window"
            ]
        );
        assert!(!titles(&plan).contains(&"Help"));
    }

    #[test]
    fn a_disabled_command_keeps_its_item_greyed() {
        let plan = plan_with_status(&Status {
            disabled: &["sync:full"],
            ..Status::default()
        });

        assert!(!plan.item("sync:full").unwrap().enabled);
        assert!(plan.item("sync:refresh").unwrap().enabled);
    }

    #[test]
    fn a_paused_plan_has_no_accelerators_and_no_native_items() {
        let place = place_with_views(&["Sprint", "Backlog"], Some(1));
        let paused = paused_plan_for(&place);

        assert!(paused.items().all(|(_, item)| item.accelerator.is_none()));
        for menu in &paused.menus {
            assert!(
                menu.entries
                    .iter()
                    .all(|entry| !matches!(entry, PlannedEntry::Native(..))),
                "{}",
                menu.title
            );
        }
    }

    #[test]
    fn a_paused_plan_keeps_every_menu_title_and_lists_the_same_shortcuts() {
        let place = place_with_views(&["Sprint", "Backlog"], Some(1));
        let live = plan_for(&place);
        let paused = paused_plan_for(&place);

        assert_eq!(titles(&paused), titles(&live));
        assert_eq!(paused.shortcuts(), live.shortcuts());
        let settings = live
            .shortcuts()
            .into_iter()
            .find(|shortcut| shortcut.command == "app:settings")
            .unwrap();
        assert_eq!(settings.key.as_deref(), Some("Mod+,"));
    }
}
