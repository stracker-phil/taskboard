//! The owner's shortcut overrides (`keybindings.json`) on Burrow's `KeybindingsStore`:
//! `{ "commandId": "Mod+Shift+K" | null }`, `null` for a command left without a key. The defaults live in
//! the page, so the store keeps whatever the page saves, in Burrow's stored form.

use std::path::Path;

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
        Self {
            store: keybindings::KeybindingsStore::open(dir.join("keybindings.json"), &[]),
        }
    }

    pub fn get(&self) -> Keybindings {
        self.store.overrides()
    }

    /// Replaces all overrides and returns them as saved.
    pub async fn update(&self, bindings: Keybindings) -> AppResult<Keybindings> {
        let defaults = defaults_unequal_to(&bindings);
        self.store
            .apply_async(KeyEdit::replace(bindings), defaults)
            .await
            .map_err(AppError::from)?;
        Ok(self.store.overrides())
    }
}

/// Any valid binding: it only has to differ from a `null` override.
const DEFAULT_FOR_UNBOUND: &str = "F24";

/// `KeyEdit::replace` leaves out an override equal to its default, and without a default a `null` would
/// count as one. Rust does not know the page's defaults, so each command gets one its override is not.
/// Keyed by trimmed id, as Burrow keys the overrides.
fn defaults_unequal_to(bindings: &Keybindings) -> KeyDefaults {
    KeyDefaults::new(bindings.iter().map(|(id, binding)| {
        let default = binding.is_none().then_some(DEFAULT_FOR_UNBOUND);
        (id.trim().to_string(), default)
    }))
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
