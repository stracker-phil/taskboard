//! The fake Jira in the debug app: started at launch, connected on first launch, changed by `dev drift` and
//! `dev seed-synthetic`.

use std::sync::OnceLock;

use serde_json::json;
use tauri::{AppHandle, Manager};

use crate::connection::{self, ConnectionInput};
use crate::error::{AppError, AppResult};
use crate::jira::TokenKind;
use crate::lists::{self, SpaceUpdate};
use crate::state::AppState;
use crate::sync::{Job, SyncEngine};
use crate::test_support::demo::{self, ME_EMAIL};
use crate::test_support::fake_jira::{DEMO_TOKEN, FakeJira};

/// Where the debug build serves the demo Jira site.
pub const FAKE_JIRA_PORT: u16 = 47_470;

static FAKE: OnceLock<FakeJira> = OnceLock::new();

/// Serves the demo site on `FAKE_JIRA_PORT` (ADR 0022) until the app quits. Syncs once it is up: the sync
/// queued at launch may have run before.
pub fn start_fake_jira(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let now = chrono::Utc::now();
        let fake = match FakeJira::start_on(FAKE_JIRA_PORT, demo::demo_at(now), now).await {
            Ok(fake) => fake,
            Err(e) => {
                log::warn!(
                    "The fake Jira couldn't start on port {FAKE_JIRA_PORT}: {:?}",
                    e.kind()
                );
                return;
            }
        };
        let url = fake.url();
        log::info!("Fake Jira serves the demo site at {url}");
        let _ = FAKE.set(fake);
        if let Err(e) = connect_to_fake(&app, url.as_str()).await {
            log::warn!(
                "Couldn't connect the debug app to the fake Jira: {:?}",
                e.kind()
            );
        }
        app.state::<SyncEngine>().queue(Job::Full);
    });
}

async fn connect_to_fake(app: &AppHandle, url: &str) -> AppResult<()> {
    let state = app.state::<AppState>();
    if !state.settings.get().connection.site_url.is_empty() {
        return Ok(());
    }
    let input = ConnectionInput {
        site_url: url.into(),
        email: ME_EMAIL.into(),
        token_kind: TokenKind::Classic,
        token_expires: None,
        cloud_id: None,
    };
    let today = chrono::Local::now().date_naive();
    connection::save(
        &state.settings,
        &state.jira,
        input,
        Some(DEMO_TOKEN.into()),
        today,
    )
    .await?;
    // The demo site may be changed freely.
    state
        .settings
        .edit(|s| s.behaviour.allow_jira_changes = true)
        .await?;
    let client = state.jira.client(&state.settings.get().connection)?;
    let projects = connection::refresh_projects(&state.db, &client).await?;
    for space in demo::demo_spaces().iter().filter(|s| s.tracked) {
        if let Some(project) = projects.iter().find(|p| p.key == space.key) {
            connection::fetch_versions(&state.db, &client, project.id.clone()).await?;
            connection::track_project(&state.db, project.id.clone(), true).await?;
            let look = SpaceUpdate {
                name: None,
                icon: Some(space.icon.to_string()),
                color: space
                    .color
                    .map(|token| token.trim_start_matches("space-tile-").to_string()),
                client: space.client.map(str::to_string),
            };
            lists::space_update(&state.db, project.id.clone(), look).await?;
        }
    }
    log::info!("Connected the debug app to the fake Jira");
    Ok(())
}

fn running() -> AppResult<&'static FakeJira> {
    FAKE.get()
        .ok_or_else(|| AppError::NotConnected("The fake Jira isn't running".into()))
}

/// `taskboard dev seed-synthetic <count>`: serves `count` generated issues instead of the demo tables, then
/// empties the cache and syncs them.
pub async fn seed_synthetic(app: &AppHandle, count: usize) -> AppResult<String> {
    let fake = running()?;
    fake.replace_data(demo::synthetic(count));
    app.state::<AppState>().db.reset_cache().await?;
    app.state::<SyncEngine>().queue(Job::Full);
    Ok(format!(
        "Serving {count} generated issues; syncing them now"
    ))
}

/// `taskboard dev drift`: changes the demo site the way a working day would, for the next sync to find.
pub fn drift() -> AppResult<String> {
    let fake = running()?;
    fake.set_now(chrono::Utc::now());
    let colleague = demo::demo()
        .users
        .into_iter()
        .find(|u| u["displayName"] == "Jonas Reiter")
        .ok_or_else(|| AppError::Internal("The demo site has no Jonas Reiter".into()))?;
    fake.add_comment(
        "NW-1042",
        colleague,
        "Pushed a fix for the totals, please have a look.",
    );
    let people = demo::demo().users;
    let person = |name: &str| {
        people
            .iter()
            .find(|u| u["displayName"] == name)
            .cloned()
            .ok_or_else(|| AppError::Internal(format!("The demo site has no {name}")))
    };
    fake.add_mention(
        "NW-1049",
        person("Marta Klein")?,
        "Can you double-check the Apple Pay button on Safari,",
        &person("Alex Morgan")?,
    );
    let done = demo::demo()
        .statuses
        .into_iter()
        .find(|s| s["name"] == "Done")
        .ok_or_else(|| AppError::Internal("The demo site has no Done status".into()))?;
    fake.edit_issue("NW-1044", |fields| fields["status"] = done);
    fake.edit_issue("NW-1049", |fields| {
        fields["priority"] = json!({ "id": "4", "name": "Low" })
    });
    let added = fake.add_issue("NW-1042", "NW", "Update the cookie banner copy");
    fake.delete_issue("NW-1055");
    // An app account's changes, which stay read while automations are ignored.
    let automation = person("Test Runner")?;
    fake.add_comment(
        "NW-1047",
        automation.clone(),
        "Automated run finished: 42 of 42 checks passed.",
    );
    let (highest, high) = (
        json!({ "id": "1", "name": "Highest" }),
        json!({ "id": "2", "name": "High" }),
    );
    let item = json!({
        "field": "priority", "fieldtype": "jira", "fieldId": "priority",
        "from": highest["id"], "fromString": highest["name"], "to": high["id"], "toString": high["name"],
    });
    fake.edit_issue_as("NW-1038", automation, vec![item], |fields| {
        fields["priority"] = high
    });
    Ok(format!(
        "Drifted the fake Jira: comment on NW-1042, a mention of you on NW-1049, NW-1044 done, NW-1049 lowered to Low, new {added}, NW-1055 deleted; Test Runner (an app) commented on NW-1047 and lowered NW-1038 to High"
    ))
}
