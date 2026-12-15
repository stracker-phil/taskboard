//! Puts the menu table for the current place up through Burrow's `MenuBar`.

use burrow_tauri::menu::{KeyOverrides, MenuBar, Plan, PlanOptions, plan_with};
use tauri::{AppHandle, Manager};

use super::items::menus;
use super::place::{self, Place};
use crate::bus::{self, Bus};

/// The plan for `place`. Menu keys are fixed: page command ids differ from the menu's `page:` ids, so the
/// owner's bindings don't reach the menu.
pub(super) fn plan_for(app: &AppHandle, place: &Place, options: PlanOptions) -> Plan {
    let commands = app.state::<Bus>();
    plan_with(
        &menus(place),
        &commands.available(app),
        &KeyOverrides::new(),
        options,
    )
}

fn options(bar: &MenuBar) -> PlanOptions {
    PlanOptions {
        keys_paused: bar.keys_paused(),
    }
}

/// Puts the menu bar up before there is a place; called once from `setup`, on the main thread.
pub fn show_first(app: &AppHandle) {
    let bar = MenuBar::new();
    let turn = bar.begin();
    bar.show(app, turn, plan_for(app, &Place::default(), options(&bar)));
    app.manage(bar);
}

pub fn refresh(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let bar = app.state::<MenuBar>().inner().clone();
        let turn = bar.begin();
        let place = place::read(&app).await;
        bar.show(&app, turn, plan_for(&app, &place, options(&bar)));
    });
}

/// A clicked check item keeps its mark until the command's refresh says otherwise; ids the bus doesn't know
/// run nothing.
pub fn clicked(app: &AppHandle, id: &str) {
    app.state::<MenuBar>().clicked(app, id);
    if app.state::<Bus>().knows(id) {
        bus::spawn(app, id, crate::usage::Via::Menu);
    }
}
