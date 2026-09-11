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
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;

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

/// Where saves live: a `saves` directory under the platform's app data path.
///
/// The webview never learns this path and has no filesystem permission at all
/// — the capability grants only `core:default`. Saving happens because the
/// shell process does it on request, which keeps the blast radius of a
/// compromised page to "can write its own save files".
pub(crate) fn saves_dir<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("no app data directory: {e}"))?
        .join("saves");
    std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    Ok(dir)
}

pub(crate) fn slot_path<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    slot: &str,
) -> Result<PathBuf> {
    let slot = sim_core::validate_slot(slot).map_err(|e| e.to_string())?;
    Ok(saves_dir(app)?.join(format!("{slot}.airl")))
}

/// File modification time in milliseconds since the epoch, for the save list.
pub(crate) fn modified_millis(path: &std::path::Path) -> f64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_millis() as f64)
        .unwrap_or(0.0)
}

/// The invokable commands.
///
/// They live in their own module because `generate_handler!` imports the
/// macros `#[tauri::command]` generates into the calling scope, which
/// collides with the functions when both sit in one module.
pub mod commands {
    use super::{
        load_content, lock, modified_millis, saves_dir, slot_path, ApplyResult, CampaignStart,
        Result, SimState,
    };
    use sim_core::{
        finance::FinanceReport, new_campaign, save, Catalog, Command, Date, SaveSlotView, Sim,
        Snapshot,
    };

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
        let sim = Sim::resume(world, content);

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

    #[tauri::command]
    pub fn finance_cmd(state: tauri::State<'_, SimState>) -> Result<FinanceReport> {
        let guard = lock(&state)?;
        let sim = guard.as_ref().ok_or("no campaign loaded")?;
        Ok(sim.finance())
    }

    /// Writes the running campaign into a named slot.
    #[tauri::command]
    pub fn write_slot_cmd<R: tauri::Runtime>(
        app: tauri::AppHandle<R>,
        state: tauri::State<'_, SimState>,
        slot: String,
    ) -> Result<SaveSlotView> {
        let path = slot_path(&app, &slot)?;
        let guard = lock(&state)?;
        let sim = guard.as_ref().ok_or("no campaign loaded")?;
        let bytes = save::save(sim.world()).map_err(|e| e.to_string())?;
        std::fs::write(&path, &bytes)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        Ok(SaveSlotView::describe(
            &slot,
            sim.world(),
            modified_millis(&path),
        ))
    }

    #[tauri::command]
    pub fn read_slot_cmd<R: tauri::Runtime>(
        app: tauri::AppHandle<R>,
        state: tauri::State<'_, SimState>,
        slot: String,
    ) -> Result<CampaignStart> {
        let path = slot_path(&app, &slot)?;
        let bytes = std::fs::read(&path).map_err(|_| format!("no save in slot '{slot}'"))?;
        let content = load_content()?;
        let world = save::load(&bytes).map_err(|e| e.to_string())?;
        let sim = Sim::resume(world, content);
        let start = CampaignStart {
            snapshot: sim.snapshot(),
            catalog: Catalog::of(sim.content()),
        };
        *lock(&state)? = Some(sim);
        Ok(start)
    }

    #[tauri::command]
    pub fn delete_slot_cmd<R: tauri::Runtime>(
        app: tauri::AppHandle<R>,
        slot: String,
    ) -> Result<()> {
        let path = slot_path(&app, &slot)?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            // Deleting something that is already gone is the outcome the
            // caller wanted.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("cannot delete {}: {e}", path.display())),
        }
    }

    /// Lists every save, newest first.
    ///
    /// Metadata comes from the saved world itself rather than a sidecar file,
    /// so a listing can never disagree with what loading the slot produces.
    #[tauri::command]
    pub fn list_saves_cmd<R: tauri::Runtime>(
        app: tauri::AppHandle<R>,
    ) -> Result<Vec<SaveSlotView>> {
        let dir = saves_dir(&app)?;
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("cannot read saves: {e}"))?;

        let mut slots = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("airl") {
                continue;
            }
            let Some(slot) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            // A corrupt or outdated file is skipped, not fatal: one bad save
            // must not make the whole list unopenable.
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Ok(world) = save::load(&bytes) else {
                continue;
            };
            slots.push(SaveSlotView::describe(slot, &world, modified_millis(&path)));
        }
        slots.sort_by(|a, b| b.saved_at.total_cmp(&a.saved_at));
        Ok(slots)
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
            commands::finance_cmd,
            commands::write_slot_cmd,
            commands::read_slot_cmd,
            commands::delete_slot_cmd,
            commands::list_saves_cmd,
        ])
}
