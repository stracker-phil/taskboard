//! The Tauri app: managed state, plugins, window and menu events, setup and the run loop.

use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use burrow_core::instance::InstanceLock;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_deep_link::DeepLinkExt;

use crate::cli::LogLevel;
use crate::db::{ANNOUNCE_EVERY, Db, LocalPart, coalesce};
use crate::events::{
    ISSUE_DETAILS_CHANGED_EVENT, ISSUES_CHANGED_EVENT, JIRA_ACTIVITY_EVENT, LOCAL_CHANGED_EVENT,
    SYNC_PROGRESS_EVENT, SYNC_STATE_EVENT,
};
use crate::handlers::handlers;
use crate::ipc::{IpcMessage, TIMEOUT};
use crate::issues::INLINE_IMAGE_SCHEME;
use crate::launch::LaunchEvent;
use crate::notify::{self, FinishedJobs, Notifier};
use crate::state::AppState;
use crate::sync::schedule::{Focus, start_schedule};
use crate::sync::{Job, SyncContext, SyncEngine, SyncEvent};
use crate::usage::{self, LaunchHow, UsageEvent, UsageLog};
use crate::{bus, menu, remote, window};

/// `instance_lock` is held until the app ends; it lets the app take over the socket. The state opens once
/// the logger runs, so what its stores say while opening reaches the log.
pub fn start(
    config_dir: PathBuf,
    socket: &Path,
    instance_lock: InstanceLock,
    initial: IpcMessage,
    log_level: LogLevel,
    hidden: bool,
) {
    let listener = listen(socket, &instance_lock);
    tauri::Builder::default()
        .manage(commands_bus())
        .plugin(burrow_tauri::log::private_log_dir())
        .plugin(burrow_tauri::log::log_plugin())
        .plugin(burrow_tauri::log::init_logging(log_level.into()))
        .plugin(burrow_tauri::log::after_logging(move |app| {
            let state = AppState::open(&config_dir).inspect_err(|e| {
                log::error!("Taskboard can't open its data: {:?}", e.kind());
            })?;
            let record_usage = state.settings.get().privacy.record_usage;
            app.manage(state);
            match app.path().app_log_dir() {
                Ok(logs) => {
                    app.manage(UsageLog::start(logs.join("usage"), record_usage));
                }
                Err(e) => log::warn!("The usage log doesn't record: no log folder ({e})"),
            }
            Ok(())
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(burrow_tauri::navigation::guard())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_notification::init())
        .register_asynchronous_uri_scheme_protocol(
            INLINE_IMAGE_SCHEME,
            |ctx, request, responder| {
                let app = ctx.app_handle().clone();
                let path = request.uri().path().to_owned();
                tauri::async_runtime::spawn(async move {
                    responder.respond(crate::issues::commands::inline_image(&app, &path).await);
                });
            },
        )
        .on_page_load(|webview, payload| {
            if payload.event() == PageLoadEvent::Started && webview.label() == window::MAIN {
                crate::launch::hold(webview.app_handle());
            }
        })
        .on_menu_event(|app, event| menu::clicked(app, event.id().as_ref()))
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(focused) = event {
                window::focused(window.app_handle(), window.label(), *focused);
            }
            if let WindowEvent::CloseRequested { api, .. } = event
                && window::close_requested(window.app_handle(), window.label())
            {
                api.prevent_close();
            }
        })
        .setup(move |app| {
            log::info!("Taskboard {} started", env!("CARGO_PKG_VERSION"));
            usage::record(
                app.handle(),
                UsageEvent::Launch {
                    how: launch_how(&initial, hidden),
                },
            );
            clear_attachments(app.handle());
            menu::show_first(app.handle());
            let state = app.state::<AppState>();
            forget_unsettled_writes(&state);
            follow_the_place_in_the_menus(app.handle(), &state);
            announce_db_changes(app.handle(), &state.db);
            announce_jira_activity(app.handle(), &state);
            give_spaces_their_lists(&state.db);
            carry_over_me_chips(app.handle(), &state);
            start_sync(app.handle(), &state);
            take_initial(app.handle(), initial);
            #[cfg(debug_assertions)]
            crate::dev::apply_window_frame(app.handle());
            #[cfg(debug_assertions)]
            crate::dev::start_fake_jira(app.handle().clone());
            if let Some(listener) = listener {
                let handler = remote::Remote(app.handle().clone());
                tauri::async_runtime::spawn(burrow_core::ipc::serve(listener, handler, TIMEOUT));
            }
            listen_for_links(app.handle());
            notify::show::install(app.handle());
            // The window starts invisible (tauri.conf.json), so a hidden start never flashes it.
            if !hidden {
                window::show_main(app.handle());
            }
            Ok(())
        })
        .invoke_handler(handlers())
        .build(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("Taskboard can't start: {e}");
            std::process::exit(2);
        })
        .run(|app, event| match event {
            // Hiding the last window must not end the app; only Quit does (with an exit code).
            RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            RunEvent::Reopen { .. } => window::show_main(app),
            RunEvent::Exit => {
                usage::record(app, UsageEvent::Quit);
                usage::close(app);
                clear_attachments(app);
                let state = app.state::<AppState>();
                if let Err(e) = tauri::async_runtime::block_on(state.db.optimize()) {
                    log::warn!("The database wasn't optimized at quit: {e}");
                }
            }
            _ => {}
        });
}

/// A command line request that started the app, a hidden start (at login), or a click in Finder or the Dock.
fn launch_how(initial: &IpcMessage, hidden: bool) -> LaunchHow {
    if initial.is_request() {
        LaunchHow::Cli
    } else if hidden {
        LaunchHow::Login
    } else {
        LaunchHow::Dock
    }
}

/// A write cut off by the last quit can't settle; its issue keeps what it shows until the sync brings more.
fn forget_unsettled_writes(state: &AppState) {
    let forgotten =
        tauri::async_runtime::block_on(state.db.write(|tx, _| crate::writes::forget_all(tx)));
    match forgotten {
        Ok(0) => {}
        Ok(count) => {
            log::info!("Forgot {count} changes to Jira that didn't settle before the last quit")
        }
        Err(e) => log::warn!("Unsettled changes to Jira weren't forgotten: {e}"),
    }
}

/// Downloaded attachments live only while the app runs.
fn clear_attachments(app: &AppHandle) {
    match crate::issues::commands::attachment_cache(app) {
        Ok(root) => crate::issues::clear_attachment_cache(&root),
        Err(e) => log::warn!("The attachment cache wasn't found: {e}"),
    }
}

/// A launch for the page waits for it; a request (`taskboard open`, `go`) that started the app runs now, and
/// its failure shows in the window, as no terminal waits for the answer.
fn take_initial(app: &AppHandle, initial: IpcMessage) {
    if matches!(
        initial,
        IpcMessage::Activate { .. } | IpcMessage::Error { .. } | IpcMessage::Show { .. }
    ) {
        if let Some(event) = LaunchEvent::from_message(initial) {
            crate::launch::send(app, event);
        }
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = remote::handle(app.clone(), initial).await {
            crate::launch::queue(&app, IpcMessage::Error { message: e.message });
        }
    });
}

/// The menus check the shown layout and list the level's views, so they follow every move.
fn follow_the_place_in_the_menus(app: &AppHandle, state: &AppState) {
    let handle = app.clone();
    state.nav.on_move(Box::new(move || menu::refresh(&handle)));
    menu::refresh(app);
}

/// Every Jira request starting or ending, for the status bar.
fn announce_jira_activity(app: &AppHandle, state: &AppState) {
    let app = app.clone();
    state
        .jira
        .in_flight()
        .set_notifier(Box::new(move |activity| {
            if let Err(e) = app.emit(JIRA_ACTIVITY_EVENT, activity) {
                log::warn!("Couldn't announce the Jira activity: {e}");
            }
        }));
}

/// A sync stores a page every few milliseconds; the page hears about them at most every `ANNOUNCE_EVERY`.
fn announce_db_changes(app: &AppHandle, db: &Db) {
    let app = app.clone();
    db.set_notifier(coalesce(
        ANNOUNCE_EVERY,
        Box::new(move |changes| {
            if changes.local.iter().any(|part| {
                matches!(
                    part,
                    LocalPart::Views | LocalPart::Lists | LocalPart::Spaces
                )
            }) {
                menu::refresh(&app);
            }
            let issues = changes.issues_event();
            let details = changes.details_event();
            let sent = issues
                .map(|event| app.emit(ISSUES_CHANGED_EVENT, event))
                .into_iter()
                .chain(details.map(|event| app.emit(ISSUE_DETAILS_CHANGED_EVENT, event)))
                .chain(
                    changes
                        .local_event()
                        .map(|event| app.emit(LOCAL_CHANGED_EVENT, event)),
                );
            for result in sent {
                if let Err(e) = result {
                    log::warn!("Couldn't announce a data change: {e}");
                }
            }
        }),
    ));
}

/// Spaces tracked before this Taskboard knew filter lists get their defaults.
fn give_spaces_their_lists(db: &Db) {
    let db = db.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::lists::ensure_tracked_spaces(&db).await {
            log::warn!("Couldn't create the default filter lists: {e}");
        }
    });
}

/// Views whose place kept the Me chip on before views saved it (ADR 0038) save it now, once. Read before the
/// page can save a place, which would drop the old key.
fn carry_over_me_chips(app: &AppHandle, state: &AppState) {
    let ids = state.places.legacy_only_mine();
    if ids.is_empty() {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let carried = match crate::views::seed_only_mine(&state.db, ids).await {
            Ok(()) => state.places.forget_legacy_only_mine().await,
            Err(e) => Err(e),
        };
        if let Err(e) = carried {
            log::warn!("Couldn't carry over the views' Me chips: {e}");
        }
    });
}

/// The one sync task; its state and progress reach every window as events.
fn start_sync(app: &AppHandle, state: &AppState) {
    let handle = app.clone();
    let ctx = SyncContext {
        settings: state.settings.clone(),
        access: state.jira.clone(),
        db: state.db.clone(),
    };
    let ctx_for_schedule = ctx.clone();
    let focus = Focus::default();
    let notifier = start_notifier(&state.db);
    let jobs = FinishedJobs::default();
    let watched_focus = focus.clone();
    let notify_ctx = ctx.clone();
    let engine = SyncEngine::start(
        ctx,
        Arc::new(move |event| {
            if let SyncEvent::State(state) = &event
                && let Some(job) = jobs.observe(state)
            {
                // Only a change sync's news is announced, and not while the window is in front.
                let announce = job == Job::Delta && !watched_focus.get();
                notify_after_sync(&handle, &notifier, &notify_ctx, announce);
            }
            let sent = match event {
                SyncEvent::State(state) => handle.emit(SYNC_STATE_EVENT, state),
                SyncEvent::Progress(progress) => handle.emit(SYNC_PROGRESS_EVENT, progress),
            };
            if let Err(e) = sent {
                log::warn!("Couldn't announce the sync: {e}");
            }
        }),
    );
    start_schedule(ctx_for_schedule, engine.clone(), focus.clone());
    app.manage(focus);
    app.manage(engine);
}

/// Starts after the changes already cached, so a launch announces nothing old.
fn start_notifier(db: &Db) -> Notifier {
    tauri::async_runtime::block_on(Notifier::start(db)).unwrap_or_else(|e| {
        log::warn!("Notifications start from scratch: {e}");
        Notifier::default()
    })
}

fn notify_after_sync(app: &AppHandle, notifier: &Notifier, ctx: &SyncContext, announce: bool) {
    let (app, notifier, ctx) = (app.clone(), notifier.clone(), ctx.clone());
    tauri::async_runtime::spawn(async move {
        match notifier.take(&ctx.db, &ctx.settings.get(), announce).await {
            Ok(notices) => {
                if !notices.is_empty() {
                    log::info!("Announcing {} notifications", notices.len());
                }
                for notice in &notices {
                    notify::show::show(&app, notice);
                }
            }
            Err(e) => log::warn!("Couldn't look for news to announce: {e}"),
        }
    });
}

fn commands_bus() -> bus::Bus {
    let mut commands = bus::new();
    bus::register(&mut commands);
    crate::nav::commands::register(&mut commands);
    crate::notify::commands::register(&mut commands);
    commands
}

/// Links (`taskboard://…`) open what they name (`docs/links.md`).
fn listen_for_links(app: &AppHandle) {
    let handle = app.clone();
    app.deep_link().on_open_url(move |event| {
        log::info!("Opened by a link");
        window::show_main(&handle);
        follow_links(&handle, event.urls());
    });
    // The link that started the app may have come before the listener.
    match app.deep_link().get_current() {
        Ok(Some(urls)) => follow_links(app, urls),
        Ok(None) => {}
        Err(e) => log::warn!("Couldn't read the link that started the app: {e}"),
    }
}

fn follow_links(app: &AppHandle, urls: Vec<tauri::Url>) {
    for url in urls {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            remote::links::open(&app, url.as_str()).await;
        });
    }
}

/// Bound before the app is built, so a client connecting meanwhile waits instead of finding no instance.
/// Without the socket the app still runs, only without single-instance handoff.
fn listen(socket: &Path, instance_lock: &InstanceLock) -> Option<UnixListener> {
    burrow_core::ipc::bind(socket, instance_lock)
        .inspect_err(|e| log::warn!("Cannot listen on {}: {e}", socket.display()))
        .ok()
}
