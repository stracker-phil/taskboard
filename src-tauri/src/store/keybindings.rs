//! The owner's shortcut overrides (`keybindings.json`) on Burrow's `KeybindingsStore`:
//! `{ "commandId": "Mod+Shift+K" | null }`, `null` for a command left without a key. The defaults live in
//! the page, which sends each change as one edit; the store keeps the keys in Burrow's stored form.

use std::path::Path;

use burrow_core::json_file::Loaded;
use burrow_core::keybindings::{self, KeyDefaults, KeyEdit};

use crate::error::{AppError, AppResult};

/// `None` means the owner unbound the command.
pub type Keybindings = burrow_core::keys::KeyOverrides;

pub struct KeybindingsStore {
    store: keybindings::KeybindingsStore,
}

impl KeybindingsStore {
    /// Reads bindings in any spelling and drops unreadable ones; the next change writes the stored form.
    pub fn open(dir: &Path) -> Self {
        let store =
            keybindings::KeybindingsStore::open_known(dir.join("keybindings.json"), &[], |_| true);
        Self { store }
    }

    /// Where a broken shortcuts file was moved at launch; the keys started from the defaults then.
    pub fn moved_aside(&self) -> Option<&Path> {
        match self.store.loaded() {
            Loaded::MovedAside { to } => Some(to),
            _ => None,
        }
    }

    pub fn get(&self) -> Keybindings {
        self.store.overrides()
    }

    /// Applies one change to the stored keys and returns all overrides as saved, so two windows never undo each
    /// other's.
    pub async fn edit(&self, edit: KeyEdit) -> AppResult<Keybindings> {
        // The defaults live in the page, which sends a default key as a reset.
        self.store
            .apply_async(edit, KeyDefaults::default())
            .await
            .map_err(AppError::from)?;
        Ok(self.store.overrides())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;
    use crate::test_support::temp_config_dir;
    use serde_json::json;

    fn bindings<const N: usize>(entries: [(&str, Option<&str>); N]) -> Keybindings {
        entries
            .into_iter()
            .map(|(id, binding)| (id.to_string(), binding.map(str::to_string)))
            .collect()
    }

    #[test]
    fn without_a_file_there_are_no_overrides() {
        let dir = temp_config_dir();
        assert_eq!(KeybindingsStore::open(dir.path()).get(), Keybindings::new());
    }

    #[test]
    fn without_a_file_nothing_is_moved_aside() {
        let dir = temp_config_dir();
        assert_eq!(KeybindingsStore::open(dir.path()).moved_aside(), None);
    }

    #[test]
    fn a_valid_file_is_not_moved_aside() {
        let dir = temp_config_dir();
        std::fs::write(
            dir.path().join("keybindings.json"),
            r#"{"settings.toggle":"Mod+Shift+P"}"#,
        )
        .unwrap();

        assert_eq!(KeybindingsStore::open(dir.path()).moved_aside(), None);
    }

    #[test]
    fn a_broken_file_is_moved_aside_and_the_keys_start_from_the_defaults() {
        let dir = temp_config_dir();
        std::fs::write(dir.path().join("keybindings.json"), "not json").unwrap();

        let store = KeybindingsStore::open(dir.path());

        let moved = store.moved_aside().expect("the broken file is moved aside");
        assert!(moved.exists());
        assert_eq!(moved.parent(), Some(dir.path()));
        assert_ne!(moved, dir.path().join("keybindings.json"));
        assert_eq!(store.get(), Keybindings::new());
    }

    /// An edit as the Shortcuts page sends it.
    fn page_edit(json: serde_json::Value) -> KeyEdit {
        serde_json::from_value(json).unwrap()
    }

    fn set(command: &str, binding: &str) -> KeyEdit {
        page_edit(json!({"action": "set", "command": command, "binding": binding}))
    }

    fn clear(command: &str) -> KeyEdit {
        page_edit(json!({"action": "clear", "command": command}))
    }

    #[tokio::test]
    async fn set_and_cleared_keys_survive_a_reopen() {
        let dir = temp_config_dir();
        let store = KeybindingsStore::open(dir.path());

        store
            .edit(set("settings.toggle", "Mod+Shift+P"))
            .await
            .unwrap();
        let returned = store.edit(clear("window.hide")).await.unwrap();

        let expected = bindings([
            ("settings.toggle", Some("Mod+Shift+P")),
            ("window.hide", None),
        ]);
        assert_eq!(returned, expected);
        assert_eq!(KeybindingsStore::open(dir.path()).get(), expected);
    }

    #[tokio::test]
    async fn a_set_binding_is_returned_and_persisted_in_the_stored_form() {
        for (input, stored) in [("shift+cmd+k", "Mod+Shift+K"), ("CmdOrCtrl+Comma", "Mod+,")] {
            let dir = temp_config_dir();

            let returned = KeybindingsStore::open(dir.path())
                .edit(set("a.one", input))
                .await
                .unwrap();

            let expected = bindings([("a.one", Some(stored))]);
            assert_eq!(returned, expected, "{input}");
            assert_eq!(
                KeybindingsStore::open(dir.path()).get(),
                expected,
                "{input}"
            );
        }
    }

    #[tokio::test]
    async fn taking_a_key_leaves_its_holder_without_one_in_the_same_edit() {
        let dir = temp_config_dir();
        let store = KeybindingsStore::open(dir.path());
        store.edit(set("a.holder", "Mod+J")).await.unwrap();

        let returned = store
            .edit(page_edit(json!({
                "action": "set",
                "command": "a.taker",
                "binding": "Mod+J",
                "takenFrom": ["a.holder", "a.default_holder"],
            })))
            .await
            .unwrap();

        let expected = bindings([
            ("a.holder", None),
            ("a.default_holder", None),
            ("a.taker", Some("Mod+J")),
        ]);
        assert_eq!(returned, expected);
        assert_eq!(KeybindingsStore::open(dir.path()).get(), expected);
    }

    #[tokio::test]
    async fn a_reset_removes_the_override() {
        let dir = temp_config_dir();
        let store = KeybindingsStore::open(dir.path());
        store.edit(set("a.one", "Mod+J")).await.unwrap();
        store.edit(clear("a.two")).await.unwrap();

        let returned = store
            .edit(page_edit(json!({"action": "reset", "command": "a.one"})))
            .await
            .unwrap();

        let expected = bindings([("a.two", None)]);
        assert_eq!(returned, expected);
        assert_eq!(KeybindingsStore::open(dir.path()).get(), expected);
    }

    #[tokio::test]
    async fn an_unusable_edit_is_refused_and_leaves_the_keys_as_they_were() {
        let dir = temp_config_dir();
        let store = KeybindingsStore::open(dir.path());
        store.edit(set("a.holder", "Mod+J")).await.unwrap();
        let before = bindings([("a.holder", Some("Mod+J"))]);

        for (command, binding) in [
            ("a.one", "Hyper+K"),
            ("a.one", "Mod+"),
            ("a.one", "Mod+Shift"),
            ("", "Mod+J"),
        ] {
            let edit = page_edit(json!({
                "action": "set",
                "command": command,
                "binding": binding,
                "takenFrom": ["a.holder"],
            }));

            let error = store.edit(edit).await.unwrap_err();

            assert_eq!(
                error.kind(),
                ErrorKind::InvalidInput,
                "{command:?} {binding}"
            );
            assert_eq!(store.get(), before, "{command:?} {binding}");
            assert_eq!(
                KeybindingsStore::open(dir.path()).get(),
                before,
                "{command:?} {binding}"
            );
        }
    }

    #[test]
    fn a_hand_edited_file_in_the_stored_form_keeps_valid_entries_and_drops_malformed_ones() {
        let dir = temp_config_dir();
        std::fs::write(
            dir.path().join("keybindings.json"),
            r#"{"settings.toggle": "Mod+Shift+P", "window.hide": null, "zoom.in": "Mod++", "bad.one": "Mod+"}"#,
        )
        .unwrap();

        assert_eq!(
            KeybindingsStore::open(dir.path()).get(),
            bindings([
                ("settings.toggle", Some("Mod+Shift+P")),
                ("window.hide", None),
                ("zoom.in", Some("Mod++")),
            ])
        );
    }

    #[test]
    fn a_hand_edited_file_in_another_spelling_reads_in_the_stored_form() {
        let dir = temp_config_dir();
        std::fs::write(
            dir.path().join("keybindings.json"),
            r#"{"palette.open": "Cmd+Shift+Up"}"#,
        )
        .unwrap();

        assert_eq!(
            KeybindingsStore::open(dir.path()).get(),
            bindings([("palette.open", Some("Mod+Shift+ArrowUp"))])
        );
    }

    #[tokio::test]
    async fn ids_with_other_characters_are_kept() {
        let dir = temp_config_dir();
        let saved = bindings([("page:foo-bar", Some("Mod+Shift+B"))]);

        let returned = KeybindingsStore::open(dir.path())
            .edit(set("page:foo-bar", "Mod+Shift+B"))
            .await
            .unwrap();

        assert_eq!(returned, saved);
        assert_eq!(KeybindingsStore::open(dir.path()).get(), saved);
    }
}
