//! End-to-end tests of the IPC contract.
//!
//! These drive the commands through a headless Tauri app exactly the way the
//! webview does — same command names, same argument casing, same JSON coming
//! back. That matters more than it sounds: the argument names the frontend
//! sends are camelCase strings with no compiler checking them, so a renamed
//! parameter in Rust would otherwise fail only at runtime, on a player's
//! machine, as an unexplained "command not found".

use serde_json::{json, Value};
use tauri::test::{
    get_ipc_response, mock_builder, mock_context, noop_assets, MockRuntime, INVOKE_KEY,
};
use tauri::webview::InvokeRequest;
use tauri::WebviewWindow;

fn app_window() -> WebviewWindow<MockRuntime> {
    let app = sim_ffi::register(mock_builder())
        .build(mock_context(noop_assets()))
        .expect("headless app builds");
    tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .expect("window builds")
}

/// The origin the app's own webview loads from, which is what makes a call a
/// local one rather than a remote page asking for permissions it does not
/// have. It differs by platform: WebView2 on Windows (and Android) serves the
/// app over `http://tauri.localhost`, WebKit on Linux and macOS over the custom
/// `tauri://` scheme. Hard-coding the Windows form made every call look remote
/// on Linux, and Tauri refused them with "not allowed" - the tests only ever
/// passed on the machine they were written on.
fn local_origin() -> tauri::Url {
    if cfg!(any(windows, target_os = "android")) {
        "http://tauri.localhost".parse().unwrap()
    } else {
        "tauri://localhost".parse().unwrap()
    }
}

/// Invokes a command the way the webview does and returns the JSON payload.
fn invoke(window: &WebviewWindow<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    get_ipc_response(
        window,
        InvokeRequest {
            cmd: command.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: local_origin(),
            body: body.into(),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize::<Value>().expect("response is JSON"))
}

fn start_campaign(window: &WebviewWindow<MockRuntime>) -> Value {
    invoke(
        window,
        "new_campaign_cmd",
        json!({
            "airlineName": "IPC Air",
            "homeBase": "EDDF",
            "year": 2000,
            "month": 1,
            "day": 1,
            "seed": 4242.0,
        }),
    )
    .expect("campaign starts")
}

#[test]
fn a_campaign_starts_and_returns_a_world() {
    let window = app_window();
    let start = start_campaign(&window);

    assert_eq!(start["snapshot"]["airlineName"], "IPC Air");
    assert_eq!(start["snapshot"]["homeBase"], "EDDF");
    assert_eq!(start["snapshot"]["aircraft"].as_array().unwrap().len(), 1);
    assert!(start["catalog"]["airports"].as_array().unwrap().len() >= 10);
    assert!(start["catalog"]["aircraftTypes"].as_array().unwrap().len() >= 3);
}

#[test]
fn commands_before_a_campaign_are_refused() {
    let window = app_window();
    let error = invoke(&window, "snapshot_cmd", json!({})).expect_err("should refuse");
    assert_eq!(error, "no campaign loaded");
}

/// The full loop the player drives, over IPC: open a route, staff it, fly a
/// day, and get money and passengers back.
#[test]
fn a_day_can_be_flown_over_ipc() {
    let window = app_window();
    let start = start_campaign(&window);
    let aircraft_id = start["snapshot"]["aircraft"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let after_route = invoke(
        &window,
        "apply_cmd",
        json!({ "commands": [{
            "kind": "openRoute",
            "origin": "EDDF",
            "destination": "EDDH",
            "price": 60.0,
            "dailyFrequency": 4
        }]}),
    )
    .expect("route opens");
    let route_id = after_route["snapshot"]["routes"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let flown = invoke(
        &window,
        "apply_cmd",
        json!({ "commands": [
            { "kind": "assignAircraft", "aircraftId": aircraft_id, "routeId": route_id },
            { "kind": "skipDay" }
        ]}),
    )
    .expect("day is flown");

    let events = flown["events"].as_array().unwrap();
    assert!(
        events.iter().any(|e| e["kind"] == "flightArrived"),
        "expected arrivals, got {events:?}"
    );
    let day_end = events
        .iter()
        .find(|e| e["kind"] == "dayEnded")
        .expect("a day should have ended");
    assert!(day_end["passengers"].as_u64().unwrap() > 0, "nobody flew");
    assert!(
        day_end["revenue"].as_f64().unwrap() > 0.0,
        "no revenue booked"
    );
}

/// A rejected command must come back as an event the UI can show, not as a
/// transport-level failure — the frontend distinguishes the two.
#[test]
fn a_rejected_command_returns_as_an_event() {
    let window = app_window();
    start_campaign(&window);

    let result = invoke(
        &window,
        "apply_cmd",
        json!({ "commands": [{
            "kind": "openRoute",
            "origin": "EDDF",
            "destination": "EDDF",
            "price": 100.0,
            "dailyFrequency": 1
        }]}),
    )
    .expect("the call itself succeeds");

    let events = result["events"].as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], "commandRejected");
    assert_eq!(events[0]["reason"]["kind"], "degenerateRoute");
}

#[test]
fn a_save_round_trips_through_ipc() {
    let window = app_window();
    start_campaign(&window);
    invoke(
        &window,
        "apply_cmd",
        json!({ "commands": [{ "kind": "skipDay" }] }),
    )
    .unwrap();

    let bytes = invoke(&window, "save_cmd", json!({})).expect("save works");
    let bytes = bytes.as_array().expect("save is a byte array").clone();
    assert!(!bytes.is_empty());

    let before = invoke(&window, "snapshot_cmd", json!({})).unwrap();
    let restored = invoke(&window, "load_save_cmd", json!({ "bytes": bytes })).expect("load works");
    assert_eq!(restored["snapshot"]["cash"], before["cash"]);
    assert_eq!(restored["snapshot"]["day"], before["day"]);
}

/// The optional field the frontend types as `string | null`. serde encodes
/// `Option::None` as JSON null here, matching the generated TypeScript — the
/// wasm facade needs an explicit serializer setting to do the same, so this is
/// worth pinning on both sides.
#[test]
fn an_unassigned_aircraft_reports_a_null_route() {
    let window = app_window();
    let start = start_campaign(&window);
    assert_eq!(start["snapshot"]["aircraft"][0]["routeId"], Value::Null);
}

#[test]
fn the_finance_report_comes_back_over_ipc() {
    let window = app_window();
    start_campaign(&window);
    invoke(
        &window,
        "apply_cmd",
        json!({ "commands": [{ "kind": "skipDay" }] }),
    )
    .unwrap();

    let report = invoke(&window, "finance_cmd", json!({})).expect("finance works");
    assert_eq!(report["days"].as_array().unwrap().len(), 1);
    assert_eq!(report["lifetime"]["days"], 1);
    assert!(report["cash"].as_f64().unwrap() > 0.0);
}

/// The slot name becomes a filename in the shell process, so a name that
/// escapes the save directory must be refused before it ever reaches the
/// filesystem.
#[test]
fn slot_names_that_escape_the_directory_are_refused() {
    let window = app_window();
    start_campaign(&window);

    for bad in ["../escape", "a/b", "..", "", "with space"] {
        let error = invoke(&window, "write_slot_cmd", json!({ "slot": bad }))
            .expect_err("should refuse the slot name");
        assert!(
            error.as_str().is_some(),
            "expected a message for slot {bad:?}, got {error:?}"
        );
    }
}

#[test]
fn reading_a_slot_that_was_never_written_fails_cleanly() {
    let window = app_window();
    start_campaign(&window);
    let error = invoke(&window, "read_slot_cmd", json!({ "slot": "nothinghere" }))
        .expect_err("should report a missing save");
    assert!(
        error.as_str().unwrap().contains("nothinghere"),
        "message should name the slot: {error:?}"
    );
}
