//! The commands a notification's button runs.

use burrow_core::bus::Spec;
use tauri::AppHandle;

use crate::bus::Bus;
use crate::window;

pub fn register(bus: &mut Bus) {
    bus.add_family(
        Spec::new("issue:open:", "Open Issue")
            .help("Show the window with the issue (by key) in the full Issue view")
            .hidden()
            .family("<key>")
            .run(|app, key| async move {
                window::show_main(&app);
                crate::remote::open_issue(&app, key, false).await
            }),
    );
    bus.add(
        Spec::new("inbox:show", "Show Notifications")
            .help("Show the window with the inbox open")
            .hidden()
            .run(|app: AppHandle| async move {
                window::run_page_command(&app, "page:inbox.open");
                Ok(())
            }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registered() -> Bus {
        let mut bus = crate::bus::new();
        register(&mut bus);
        bus
    }

    #[test]
    fn opening_an_issue_by_key_is_a_hidden_family() {
        let bus = registered();

        for id in ["issue:open:NW-1042", "issue:open:LUM-309"] {
            assert!(bus.knows(id), "{id}");
            let info = bus.info(id).unwrap();
            assert_eq!(info.title, "Open Issue", "{id}");
            assert!(info.hidden, "{id}");
        }
        assert_eq!(bus.family("issue:open:").unwrap().arg, "<key>");
    }

    #[test]
    fn showing_the_notifications_is_a_hidden_command() {
        let bus = registered();

        assert!(bus.knows("inbox:show"));
        let info = bus.info("inbox:show").unwrap();
        assert_eq!(info.title, "Show Notifications");
        assert!(info.hidden);
        assert!(!bus.knows("unread:show"));
    }
}
