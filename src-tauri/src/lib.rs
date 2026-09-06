//! The shell.
//!
//! Deliberately thin: it opens a window, hands the simulation commands to
//! `sim-ffi` and does nothing else. Every rule lives in the core, so the
//! desktop and mobile builds cannot drift from the web build.

/// Shared entry point for every platform. `main.rs` calls it on desktop; on
/// Android and iOS the attribute below makes it the native entry point, so
/// there is exactly one place where the app is assembled.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    sim_ffi::register(builder)
        .run(tauri::generate_context!())
        .expect("failed to start the Airline shell");
}
