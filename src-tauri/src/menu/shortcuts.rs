//! The menu's keys as Settings → Shortcuts lists them, and resting them while it records a key.

use burrow_tauri::menu::{MenuBar, MenuShortcut, Plan};
use tauri::{AppHandle, Manager};

use super::bar::{plan_for, refresh};
use super::place::Place;

/// Every menu item that has a key, in menu order.
fn keys(plan: &Plan) -> Vec<MenuShortcut> {
    plan.shortcuts()
        .into_iter()
        .filter(|shortcut| shortcut.key.is_some())
        .collect()
}

/// The menu's keys, planned without a place, so the level's view items are not among them.
#[tauri::command]
pub fn menu_keys(app: AppHandle) -> Vec<MenuShortcut> {
    keys(&plan_for(&app, &app.state::<MenuBar>(), &Place::default()))
}

/// Rests the menu's keys while Settings records a shortcut, so a key the menu holds reaches the recorder.
#[tauri::command]
pub fn pause_menu_keys(app: AppHandle, recording: bool) {
    if app.state::<MenuBar>().pause_keys(recording) {
        refresh(&app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use burrow_core::bus::CommandStatus;
    use burrow_core::keys::KeyOverrides;
    use burrow_tauri::menu::{PlanOptions, plan, plan_with};

    struct Unknown(&'static [&'static str]);

    impl CommandStatus for Unknown {
        fn knows(&self, id: &str) -> bool {
            !self.0.contains(&id)
        }

        fn is_enabled(&self, id: &str) -> bool {
            self.knows(id)
        }

        fn is_checked(&self, _id: &str) -> bool {
            false
        }
    }

    fn keys_without(unknown: &'static [&'static str]) -> Vec<MenuShortcut> {
        keys(&plan(
            &crate::menu::menus(&Place::default()),
            &Unknown(unknown),
            &KeyOverrides::new(),
        ))
    }

    fn all_keys() -> Vec<MenuShortcut> {
        keys_without(&[])
    }

    fn find<'a>(keys: &'a [MenuShortcut], command: &str) -> Option<&'a MenuShortcut> {
        keys.iter().find(|key| key.command == command)
    }

    fn key(menu: &str, label: &str, command: &str, binding: &str) -> MenuShortcut {
        MenuShortcut {
            menu: menu.into(),
            label: label.into(),
            command: command.into(),
            default_key: Some(binding.into()),
            key: Some(binding.into()),
        }
    }

    #[test]
    fn the_keys_come_in_menu_order_starting_with_settings() {
        let keys = all_keys();

        assert_eq!(
            keys[0],
            key(crate::APP_NAME, "Settings…", "app:settings", "Mod+,")
        );
        assert_eq!(
            keys[1],
            key(crate::APP_NAME, "Quit Taskboard", "app:quit", "Mod+Q")
        );
        assert_eq!(keys[2].menu, "File");
    }

    #[test]
    fn each_key_carries_its_menu_label_command_and_stored_binding() {
        let keys = all_keys();

        for (command, expected) in [
            (
                "sync:refresh",
                key("File", "Refresh", "sync:refresh", "Mod+R"),
            ),
            (
                "sync:full",
                key("File", "Full Sync", "sync:full", "Mod+Shift+R"),
            ),
            (
                "page:view.previous",
                key(
                    "Go",
                    "Previous View",
                    "page:view.previous",
                    "Ctrl+Shift+Tab",
                ),
            ),
            (
                "page:issue.rename",
                key("Issue", "Rename…", "page:issue.rename", "F2"),
            ),
            (
                "nav:previousSpace",
                key(
                    "Go",
                    "Previous Space",
                    "nav:previousSpace",
                    "Mod+Alt+ArrowUp",
                ),
            ),
        ] {
            assert_eq!(find(&keys, command), Some(&expected), "{command}");
        }
    }

    #[test]
    fn items_without_a_key_are_left_out() {
        let keys = all_keys();

        for command in ["app:logs", "page:issue.copyKey", "app:settings:cache"] {
            assert_eq!(find(&keys, command), None, "{command}");
        }
    }

    #[test]
    fn items_of_commands_the_status_does_not_know_are_left_out() {
        let keys = keys_without(&["app:quit", "sync:refresh"]);

        assert_eq!(find(&keys, "app:quit"), None);
        assert_eq!(find(&keys, "sync:refresh"), None);
        assert_eq!(
            find(&keys, "sync:full"),
            Some(&key("File", "Full Sync", "sync:full", "Mod+Shift+R"))
        );
    }

    #[test]
    fn a_paused_plan_lists_the_same_keys() {
        let paused = keys(&plan_with(
            &crate::menu::menus(&Place::default()),
            &Unknown(&[]),
            &KeyOverrides::new(),
            PlanOptions { keys_paused: true },
        ));

        assert_eq!(paused, all_keys());
    }

    #[test]
    fn a_key_is_sent_to_the_page_in_camel_case() {
        let value = serde_json::to_value(key("File", "Refresh", "sync:refresh", "Mod+R")).unwrap();

        assert_eq!(
            value,
            serde_json::json!({
                "menu": "File",
                "label": "Refresh",
                "command": "sync:refresh",
                "defaultKey": "Mod+R",
                "key": "Mod+R",
            })
        );
    }
}
