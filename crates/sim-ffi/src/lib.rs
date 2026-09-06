//! Tauri command facade.
//!
//! The native counterpart to `sim-wasm`: same operations, same JSON shapes,
//! different transport. On desktop and mobile the simulation runs as native
//! code in the shell process rather than as WebAssembly in the webview, so the
//! frontend gets identical answers without a second implementation of anything.
//!
//! Like the wasm facade, this is conversion and locking only. Any rule that
//! appeared here would exist on desktop and not on the web — exactly the
//! divergence the architecture is shaped to prevent.

use serde::Serialize;
use sim_core::{Catalog, Content, Event, Sim, Snapshot};
use std::sync::Mutex;

/// The running campaign, owned by the shell.
///
/// A `Mutex` rather than a channel: commands are short (a skipped day is well
/// under a millisecond) and always originate from the single webview, so the
/// lock is never contended in practice and the simple thing is the right one.
#[derive(Default)]
pub struct SimState(Mutex<Option<Sim>>);

impl SimState {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }
}

/// What the frontend receives after a command batch: the events that happened
/// and the world they left behind.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub events: Vec<Event>,
    pub snapshot: Snapshot,
}

/// What starting or loading a campaign returns.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CampaignStart {
    pub snapshot: Snapshot,
    pub catalog: Catalog,
}

/// Errors cross the IPC boundary as plain strings, which is what the frontend
/// already shows the player; a structured error type here would have to be
/// mirrored in TypeScript for no gain.
pub(crate) type Result<T> = std::result::Result<T, String>;

pub(crate) fn load_content() -> Result<Content> {
    Content::embedded().map_err(|e| e.to_string())
}

/// Poisoning means a previous command panicked mid-mutation, so the world may
/// be half-updated. Refuse rather than hand back a world nobody can vouch for.
pub(crate) fn lock(state: &SimState) -> Result<std::sync::MutexGuard<'_, Option<Sim>>> {
    state
        .0
        .lock()
        .map_err(|_| "simulation state is poisoned - restart the game".to_string())
}

/// The invokable commands.
///
/// They live in their own module because `generate_handler!` imports the
/// macros `#[tauri::command]` generates into the calling scope, which
/// collides with the functions when both sit in one module.
pub mod commands {
    use super::{load_content, lock, ApplyResult, CampaignStart, Result, SimState};
    use sim_core::{new_campaign, save, Catalog, Command, Date, Sim, Snapshot};

    #[tauri::command]
    pub fn new_campaign_cmd(
        state: tauri::State<'_, SimState>,
        airline_name: String,
        home_base: String,
        year: i32,
        month: u32,
        day: u32,
        seed: f64,
    ) -> Result<CampaignStart> {
        let content = load_content()?;
        let sim = new_campaign(
            &airline_name,
            &home_base,
            Date { year, month, day },
            seed as u64,
            content,
        )
        .map_err(|e| e.to_string())?;

        let start = CampaignStart {
            snapshot: sim.snapshot(),
            catalog: Catalog::of(sim.content()),
        };
        *lock(&state)? = Some(sim);
        Ok(start)
    }

    #[tauri::command]
    pub fn load_save_cmd(
        state: tauri::State<'_, SimState>,
        bytes: Vec<u8>,
    ) -> Result<CampaignStart> {
        let content = load_content()?;
        let world = save::load(&bytes).map_err(|e| e.to_string())?;
        let sim = Sim::new(world, content);

        let start = CampaignStart {
            snapshot: sim.snapshot(),
            catalog: Catalog::of(sim.content()),
        };
        *lock(&state)? = Some(sim);
        Ok(start)
    }

    /// Applies commands in order and returns the events plus the resulting world.
    /// Batched for the same reason the wasm facade batches: the clock sends a tick
    /// several times a second and a round trip per command would dominate.
    #[tauri::command]
    pub fn apply_cmd(
        state: tauri::State<'_, SimState>,
        commands: Vec<Command>,
    ) -> Result<ApplyResult> {
        let mut guard = lock(&state)?;
        let sim = guard.as_mut().ok_or("no campaign loaded")?;
        let mut events = Vec::new();
        for command in commands {
            events.extend(sim.apply(command));
        }
        Ok(ApplyResult {
            events,
            snapshot: sim.snapshot(),
        })
    }

    #[tauri::command]
    pub fn snapshot_cmd(state: tauri::State<'_, SimState>) -> Result<Snapshot> {
        let guard = lock(&state)?;
        let sim = guard.as_ref().ok_or("no campaign loaded")?;
        Ok(sim.snapshot())
    }

    #[tauri::command]
    pub fn catalog_cmd(state: tauri::State<'_, SimState>) -> Result<Catalog> {
        let guard = lock(&state)?;
        let sim = guard.as_ref().ok_or("no campaign loaded")?;
        Ok(Catalog::of(sim.content()))
    }

    #[tauri::command]
    pub fn save_cmd(state: tauri::State<'_, SimState>) -> Result<Vec<u8>> {
        let guard = lock(&state)?;
        let sim = guard.as_ref().ok_or("no campaign loaded")?;
        save::save(sim.world()).map_err(|e| e.to_string())
    }
}

/// Registers the state and every command on a Tauri builder.
///
/// Kept here rather than in the shell binary so the shell stays a few lines of
/// wiring, and so adding a command cannot be forgotten in one platform's entry
/// point.
pub fn register<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .manage(SimState::new())
        .invoke_handler(tauri::generate_handler![
            commands::new_campaign_cmd,
            commands::load_save_cmd,
            commands::apply_cmd,
            commands::snapshot_cmd,
            commands::catalog_cmd,
            commands::save_cmd,
        ])
}
