//! WebAssembly facade.
//!
//! Thin on purpose: it converts between JS values and core types and does
//! nothing else. Any logic that crept in here would exist only in the web and
//! mobile builds and not in the native one — precisely the kind of divergence
//! this architecture is shaped to prevent.

use serde::Serialize;
use sim_core::{new_campaign, save, Catalog, Command, Content, Date, Sim};
use wasm_bindgen::prelude::*;

/// Serialises to JS with `Option::None` as `null` rather than `undefined`.
///
/// The generated TypeScript declares optional fields as `T | null`, so the
/// default `undefined` would make the types quietly wrong at exactly the place
/// this whole bridge exists to keep honest.
fn to_js<T: Serialize>(value: &T) -> Result<JsValue, JsError> {
    let serializer = serde_wasm_bindgen::Serializer::new().serialize_missing_as_null(true);
    value
        .serialize(&serializer)
        .map_err(|e| JsError::new(&e.to_string()))
}

/// A running campaign. The JS side holds one of these; every call goes
/// through it.
#[wasm_bindgen]
pub struct SimHandle {
    sim: Sim,
}

#[wasm_bindgen]
impl SimHandle {
    /// Starts a new campaign. Returns an error string rather than panicking,
    /// so a bad home base shows up as a message and not as an aborted worker.
    #[wasm_bindgen(js_name = newCampaign)]
    pub fn new_campaign(
        airline_name: &str,
        home_base: &str,
        year: i32,
        month: u32,
        day: u32,
        seed: f64,
    ) -> Result<SimHandle, JsError> {
        console_error_panic_hook::set_once();
        let content = Content::embedded().map_err(|e| JsError::new(&e.to_string()))?;
        let sim = new_campaign(
            airline_name,
            home_base,
            Date { year, month, day },
            seed as u64,
            content,
        )
        .map_err(|e| JsError::new(&e.to_string()))?;
        Ok(SimHandle { sim })
    }

    /// Restores a campaign from save bytes.
    #[wasm_bindgen(js_name = fromSave)]
    pub fn from_save(bytes: &[u8]) -> Result<SimHandle, JsError> {
        console_error_panic_hook::set_once();
        let content = Content::embedded().map_err(|e| JsError::new(&e.to_string()))?;
        let world = save::load(bytes).map_err(|e| JsError::new(&e.to_string()))?;
        Ok(SimHandle {
            sim: Sim::resume(world, content),
        })
    }

    /// Applies one command and returns the events it produced.
    pub fn apply(&mut self, command: JsValue) -> Result<JsValue, JsError> {
        let command: Command = serde_wasm_bindgen::from_value(command)
            .map_err(|e| JsError::new(&format!("malformed command: {e}")))?;
        let events = self.sim.apply(command);
        to_js(&events)
    }

    /// Applies a batch of commands in order. Saves a round trip per command
    /// when the UI replays a queue or the worker catches up after a pause.
    #[wasm_bindgen(js_name = applyAll)]
    pub fn apply_all(&mut self, commands: JsValue) -> Result<JsValue, JsError> {
        let commands: Vec<Command> = serde_wasm_bindgen::from_value(commands)
            .map_err(|e| JsError::new(&format!("malformed command list: {e}")))?;
        let mut events = Vec::new();
        for command in commands {
            events.extend(self.sim.apply(command));
        }
        to_js(&events)
    }

    pub fn snapshot(&self) -> Result<JsValue, JsError> {
        to_js(&self.sim.snapshot())
    }

    /// Airports and aircraft types. Fetched once per campaign, not per tick.
    pub fn catalog(&self) -> Result<JsValue, JsError> {
        to_js(&Catalog::of(self.sim.content()))
    }

    pub fn save(&self) -> Result<Vec<u8>, JsError> {
        save::save(self.sim.world()).map_err(|e| JsError::new(&e.to_string()))
    }

    /// The finance report. A separate call because it carries the whole
    /// history and is only wanted when someone opens that screen.
    pub fn finance(&self) -> Result<JsValue, JsError> {
        to_js(&self.sim.finance())
    }

    /// Describes the running campaign for a save listing.
    ///
    /// The browser stores saves in IndexedDB and cannot read the binary
    /// format, so it asks the simulation to describe what it is about to
    /// write. That keeps the listing on both platforms derived from the same
    /// code rather than from two hand-written summaries.
    #[wasm_bindgen(js_name = describeSave)]
    pub fn describe_save(&self, slot: &str, saved_at: f64) -> Result<JsValue, JsError> {
        let slot = sim_core::validate_slot(slot).map_err(|e| JsError::new(&e.to_string()))?;
        to_js(&sim_core::SaveSlotView::describe(
            slot,
            self.sim.world(),
            saved_at,
        ))
    }
}
