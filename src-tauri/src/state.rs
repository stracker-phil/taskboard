//! `AppState`: the stores Tauri manages, opened from the config folder.

use std::path::Path;
use std::sync::Arc;

use crate::connection::JiraAccess;
use crate::db::Db;
use crate::error::AppResult;
use crate::events::LAUNCH_EVENT;
use crate::inbox::InboxSession;
use crate::jira::Limiter;
use crate::jira::gateway::AvatarClient;
use crate::launch::PageLaunches;
use crate::nav::NavStore;
use crate::pull_requests::PullRequestStatuses;
use crate::secrets::SecretStore;
use crate::store::keybindings::KeybindingsStore;
use crate::store::modes::ModesStore;
use crate::store::places::PlaceStore;
use crate::store::settings::SettingsStore;
use crate::store::ui_state::UiStateStore;
use crate::window;
use crate::writes::Offers;

pub struct AppState {
    pub settings: SettingsStore,
    pub keybindings: KeybindingsStore,
    pub ui_state: UiStateStore,
    pub modes: ModesStore,
    pub launches: PageLaunches,
    pub db: Db,
    pub jira: JiraAccess,
    pub avatars: AvatarClient,
    pub nav: NavStore,
    pub places: PlaceStore,
    pub inbox: InboxSession,
    /// Jira's answers on what issues allow, kept for a while.
    pub offers: Offers,
    /// Pull request statuses from `gh`, kept for a while.
    pub pull_requests: PullRequestStatuses,
}

impl AppState {
    pub fn open(config_dir: &Path) -> AppResult<Self> {
        let settings = SettingsStore::open(config_dir);
        Ok(Self {
            settings,
            keybindings: KeybindingsStore::open(config_dir),
            ui_state: UiStateStore::open(config_dir),
            modes: ModesStore::open(config_dir),
            launches: PageLaunches::new(window::MAIN, LAUNCH_EVENT),
            db: Db::open(config_dir)?,
            jira: JiraAccess::new(secret_store(), Arc::new(Limiter::default())),
            avatars: AvatarClient::default(),
            nav: NavStore::open(config_dir),
            places: PlaceStore::open(config_dir),
            inbox: InboxSession::default(),
            offers: Offers::default(),
            pull_requests: PullRequestStatuses::new(crate::pull_requests::default_source()),
        })
    }
}

/// The release build keeps the token in the Keychain. The debug build only talks to the fake Jira, which takes
/// any token, so it keeps the demo token in memory (ADR 0021): no Keychain prompt after each rebuild, and no
/// owner token can end up in it.
fn secret_store() -> Arc<dyn SecretStore> {
    #[cfg(debug_assertions)]
    {
        use crate::secrets::MemorySecrets;
        use crate::test_support::demo::ME_EMAIL;
        use crate::test_support::fake_jira::DEMO_TOKEN;
        Arc::new(MemorySecrets::with(ME_EMAIL, DEMO_TOKEN))
    }
    #[cfg(not(debug_assertions))]
    {
        Arc::new(crate::secrets::release_keychain())
    }
}
