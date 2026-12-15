//! The owner's shortcut overrides (`keybindings.json`) on Burrow's `KeybindingsStore`:
//! `{ "commandId": "Mod+Shift+K" | null }`, `null` for a command left without a key. The defaults live in
//! the page, so the store keeps whatever the page saves, in Burrow's stored form.

use std::path::{Path, PathBuf};

use burrow_core::json_file::Loaded;
use burrow_core::keybindings::{self, KeyDefaults, KeyEdit};

use crate::error::{AppError, AppResult};

/// `None` means the owner unbound the command.
pub type Keybindings = burrow_core::keys::KeyOverrides;

pub struct KeybindingsStore {
    store: keybindings::KeybindingsStore,
    moved_aside: Option<PathBuf>,
}

impl KeybindingsStore {
    /// Reads bindings in any spelling and drops unreadable ones; the next change writes the stored form.
    pub fn open(dir: &Path) -> Self {
        let (store, loaded) =
            keybindings::KeybindingsStore::open_reported(dir.join("keybindings.json"), &[], |_| {
                true
            });
        let moved_aside = match loaded {
            Loaded::MovedAside { to } => Some(to),
            _ => None,
        };
        Self { store, moved_aside }
    }

    /// Where a broken shortcuts file was moved at launch; the keys started from the defaults then.
    pub fn moved_aside(&self) -> Option<&Path> {
        self.moved_aside.as_deref()
    }

    pub fn get(&self) -> Keybindings {
        self.store.overrides()
    }

    /// Replaces all overrides and returns them as saved.
    pub async fn update(&self, bindings: Keybindings) -> AppResult<Keybindings> {
        // With no defaults known, Burrow keeps every override, `null` included.
        self.store
            .apply_async(KeyEdit::replace(bindings), KeyDefaults::default())
            .await
            .map_err(AppError::from)?;
        Ok(self.store.overrides())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::temp_config_dir;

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

    #[tokio::test]
    async fn saved_overrides_including_an_unbound_command_survive_a_reopen() {
        let dir = temp_config_dir();
        let saved = bindings([
            ("settings.toggle", Some("Mod+Shift+P")),
            ("window.hide", None),
        ]);

        let returned = KeybindingsStore::open(dir.path())
            .update(saved.clone())
            .await
            .unwrap();

        assert_eq!(returned, saved);
        assert_eq!(KeybindingsStore::open(dir.path()).get(), saved);
    }

    #[tokio::test]
    async fn update_returns_and_persists_bindings_in_the_stored_form() {
        let dir = temp_config_dir();
        let store = KeybindingsStore::open(dir.path());

        let returned = store
            .update(bindings([
                ("a.one", Some("shift+cmd+k")),
                ("a.two", Some("CmdOrCtrl+Comma")),
                ("a.three", Some("Hyper+K")),
                ("a.four", Some("Mod+")),
                ("", Some("Mod+J")),
            ]))
            .await
            .unwrap();

        let expected = bindings([("a.one", Some("Mod+Shift+K")), ("a.two", Some("Mod+,"))]);
        assert_eq!(returned, expected);
        assert_eq!(KeybindingsStore::open(dir.path()).get(), expected);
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
            .update(saved.clone())
            .await
            .unwrap();

        assert_eq!(returned, saved);
        assert_eq!(KeybindingsStore::open(dir.path()).get(), saved);
    }
}
