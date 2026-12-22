//! Puts the menu table for the current place up through Burrow's `MenuBar`.

use burrow_tauri::menu::{MenuBar, Plan};
use tauri::{AppHandle, Manager, WindowEvent};

use super::items::menus;
use super::keys::menu_overrides;
use super::place::{self, Place};
use crate::bus::{self, Bus};
use crate::state::AppState;

/// The plan for `place`, with the owner's keys.
pub(super) fn plan_for(app: &AppHandle, bar: &MenuBar, place: &Place) -> Plan {
    bar.plan(&menus(place), &app.state::<Bus>().available(app))
}

/// Puts the menu bar up before there is a place; called once from `setup`, on the main thread.
pub fn show_first(app: &AppHandle) {
    let handle = app.clone();
    let bar = MenuBar::new()
        .with_keys(move || menu_overrides(handle.state::<AppState>().keybindings.get()));
    let turn = bar.begin();
    bar.show(app, turn, plan_for(app, &bar, &Place::default()));
    app.manage(bar);
}

pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let bar = app.state::<MenuBar>().inner().clone();
        let turn = bar.begin();
        let place = place::read(&app).await;
        bar.show(&app, turn, plan_for(&app, &bar, &place));
    });
}

/// Wakes keys a recording left resting, when its window loses the focus, closes or goes away.
pub fn wake_keys_on(app: &AppHandle, event: &WindowEvent) {
    // A window event can come before the first bar is managed.
    if app
        .try_state::<MenuBar>()
        .is_some_and(|bar| bar.wake_keys_on(event))
    {
        refresh(app);
    }
}

/// A clicked check item keeps its mark until the command's refresh says otherwise; ids the bus doesn't know
/// run nothing.
pub fn clicked(app: &AppHandle, id: &str) {
    app.state::<MenuBar>().clicked(app, id);
    if app.state::<Bus>().knows(id) {
        bus::spawn(app, id, crate::usage::Via::Menu);
    }
}
