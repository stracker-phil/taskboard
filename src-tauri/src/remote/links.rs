//! Follows a `taskboard://` link with what the command line does for the same request.

use burrow_core::log_text::sanitize_log_text;
use tauri::{AppHandle, Manager};

use super::places;
use crate::bus;
use crate::error::AppResult;
use crate::launch::{self, LaunchEvent};
use crate::links::{Link, parse};
use crate::usage::Via;

/// Opens what the link asks for; a link it can't follow shows why.
pub async fn open(app: &AppHandle, link: &str) {
    if let Err(message) = follow(app, link).await {
        // The message quotes the link, which anything on this Mac can write.
        log::warn!("Couldn't follow a link: {}", sanitize_log_text(&message));
        launch::queue_event(app, LaunchEvent::Error { message });
    }
}

async fn follow(app: &AppHandle, link: &str) -> Result<(), String> {
    let run = |result: AppResult<()>| result.map_err(|e| e.to_string());
    let link = parse(link)?;
    crate::usage::record_command(app, &link.usage_id(), Via::Link);
    match link {
        Link::Issue { key, new_tab } => run(places::open_issue(app, key, new_tab).await),
        Link::Go {
            level,
            view,
            new_tab,
        } => run(places::go(app, level, view, new_tab).await.map(|_| ())),
        Link::Search { text } => {
            launch::queue_event(app, LaunchEvent::Search { text });
            Ok(())
        }
        Link::Command { id } => {
            crate::window::show_main(app);
            let work = app.state::<bus::Bus>().start(app.clone(), &id);
            run(async { work?.await }.await)
        }
    }
}
