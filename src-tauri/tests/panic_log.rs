//! An integration test of its own: the panic hook is global to the process.

use std::panic;
use std::sync::Mutex;
use std::thread;

use taskboard_lib::panic_log::describe;

/// The description and the place of the last panic.
static SEEN: Mutex<Option<(String, String)>> = Mutex::new(None);

#[test]
fn a_panic_is_described_by_thread_and_place_without_its_message() {
    let cases: [(&str, fn()); 2] = [
        ("literal", || panic!("Fix the login page")),
        ("formatted", || {
            let title = String::from("Fix the login page");
            panic!("Could not save {title}")
        }),
    ];
    let previous = panic::take_hook();
    panic::set_hook(Box::new(|info| {
        let place = info.location().map(ToString::to_string).unwrap_or_default();
        *SEEN.lock().unwrap() = Some((describe(info), place));
    }));

    let seen = cases.map(|(case, run)| {
        let caught = thread::Builder::new()
            .name("demo-worker".into())
            .spawn(move || panic::catch_unwind(run).is_err())
            .unwrap()
            .join()
            .unwrap();
        (case, caught, SEEN.lock().unwrap().take())
    });
    // Back before asserting, so that a failure is reported.
    panic::set_hook(previous);

    for (case, caught, described) in seen {
        assert!(caught, "{case}");
        let (description, place) = described.unwrap();
        assert!(place.starts_with("tests/panic_log.rs:"), "{case}: {place}");
        assert_eq!(
            description,
            format!("Panic in thread demo-worker at {place}"),
            "{case}"
        );
    }
}
