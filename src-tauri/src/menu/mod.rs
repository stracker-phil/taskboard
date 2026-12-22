//! The app menu (Taskboard, File, Edit, Go, List, Issue, View, Window, Help), on Burrow's `menu`. Every custom
//! item's id is the command it runs; `page:<id>` items run the main window's own commands (the same ids its
//! keys run). The standard items (About, Services, Hide, the Edit items, Minimize) are macOS's own. Plain-letter
//! keys (J, K, P, M) stay off the menu items, so they never take a typed letter from a text field.

mod bar;
mod items;
mod keys;
pub mod palette;
pub mod place;
pub mod shortcuts;

pub use bar::{clicked, refresh, show_first, wake_keys_on};
pub use items::menus;
