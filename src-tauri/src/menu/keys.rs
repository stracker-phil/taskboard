//! The owner's keys on the menu items: overrides are stored by page command id, the menu goes by bus id.

use burrow_core::keys::KeyOverrides;

use crate::store::keybindings::Keybindings;

/// Page commands whose menu item is a bus command, as `BUS_TWINS` in `src/commands/index.ts` pairs them. Every
/// other page command's item is `page:<id>`.
const BUS_TWINS: [(&str, &str); 6] = [
    ("sidebar.toggle", "view:toggleSidebar"),
    ("bookmarksBar.toggle", "view:toggleBookmarksBar"),
    ("space.previous", "nav:previousSpace"),
    ("space.next", "nav:nextSpace"),
    ("list.previous", "nav:previousList"),
    ("list.next", "nav:nextList"),
];

pub fn menu_overrides(keys: Keybindings) -> KeyOverrides {
    keys.into_iter()
        .map(|(id, binding)| (menu_id(&id), binding))
        .collect()
}

fn menu_id(page_command: &str) -> String {
    BUS_TWINS
        .iter()
        .find(|(page, _)| *page == page_command)
        .map_or_else(
            || format!("page:{page_command}"),
            |(_, bus)| (*bus).to_owned(),
        )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use burrow_core::bus::CommandStatus;
    use burrow_tauri::menu::{Plan, plan};

    use super::*;
    use crate::menu::items::menus;
    use crate::menu::place::Place;

    /// Every command is known, enabled and unchecked.
    struct Everything;

    impl CommandStatus for Everything {
        fn knows(&self, _id: &str) -> bool {
            true
        }

        fn is_enabled(&self, _id: &str) -> bool {
            true
        }

        fn is_checked(&self, _id: &str) -> bool {
            false
        }
    }

    fn plan_with_page_keys(keys: &[(&str, Option<&str>)]) -> Plan {
        let keys: Keybindings = keys
            .iter()
            .map(|(id, binding)| (id.to_string(), binding.map(str::to_owned)))
            .collect();
        plan(
            &menus(&Place::default()),
            &Everything,
            &menu_overrides(keys),
        )
    }

    fn accelerator_of<'a>(plan: &'a Plan, command: &str) -> Option<&'a str> {
        plan.item(command).unwrap().accelerator.as_deref()
    }

    #[test]
    fn a_rebound_page_command_moves_its_item_to_the_new_key() {
        let plan = plan_with_page_keys(&[("view.new", Some("Mod+Shift+J"))]);

        assert_eq!(
            accelerator_of(&plan, "page:view.new"),
            Some("CmdOrCtrl+Shift+J")
        );
        let still_on_the_default: Vec<&str> = plan
            .items()
            .filter(|(_, item)| item.accelerator.as_deref() == Some("CmdOrCtrl+T"))
            .map(|(_, item)| item.command.as_str())
            .collect();
        assert_eq!(still_on_the_default, Vec::<&str>::new());
    }

    #[test]
    fn a_cleared_page_command_leaves_its_item_without_a_key() {
        let plan = plan_with_page_keys(&[("view.new", None)]);

        assert_eq!(accelerator_of(&plan, "page:view.new"), None);
    }

    #[test]
    fn a_rebound_twin_moves_the_key_of_its_bus_command_item() {
        let plan = plan_with_page_keys(&[("sidebar.toggle", Some("Mod+Shift+J"))]);

        assert_eq!(
            accelerator_of(&plan, "view:toggleSidebar"),
            Some("CmdOrCtrl+Shift+J")
        );
    }

    #[test]
    fn without_overrides_every_item_keeps_its_default_key() {
        let plan = plan_with_page_keys(&[]);

        assert!(plan.items().any(|(_, item)| item.default_key.is_some()));
        for (_, item) in plan.items() {
            assert_eq!(item.key, item.default_key, "{}", item.command);
        }
    }

    #[test]
    fn a_menu_only_command_keeps_its_key_whatever_the_page_overrides_hold() {
        for (page_id, binding) in [
            ("sync:refresh", Some("Mod+Shift+J")),
            ("sync:refresh", None),
            ("sync.refresh", Some("Mod+Shift+J")),
            ("sync.refresh", None),
        ] {
            let plan = plan_with_page_keys(&[(page_id, binding)]);

            assert_eq!(
                accelerator_of(&plan, "sync:refresh"),
                Some("CmdOrCtrl+R"),
                "{page_id}: {binding:?}"
            );
        }
    }

    #[test]
    fn the_bus_twins_are_the_ones_the_page_pairs() {
        // `busCommand("id", "title", "binding", "bus", …)`: the id and bus are the 1st and 4th literals.
        let page: BTreeSet<(&str, &str)> = include_str!("../../../src/commands/index.ts")
            .split("busCommand(")
            .skip(1)
            .filter(|call| call.starts_with('"'))
            .map(|call| {
                let literals: Vec<&str> = call.split('"').skip(1).step_by(2).take(4).collect();
                (literals[0], literals[3])
            })
            .collect();

        assert!(!page.is_empty());
        assert_eq!(BTreeSet::from(BUS_TWINS), page);
    }
}
