//! What the simulation reports back. Events drive the live view's ticker, the
//! news feed and the day report; they are also the only thing the UI needs in
//! order to animate, so the snapshot can stay a plain end-state view.

use crate::command::Rejection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Event {
    #[serde(rename_all = "camelCase")]
    FlightDeparted {
        aircraft_id: String,
        registration: String,
        origin: String,
        destination: String,
        passengers: u32,
        seats: u32,
    },
    #[serde(rename_all = "camelCase")]
    FlightArrived {
        aircraft_id: String,
        registration: String,
        destination: String,
        revenue: f64,
    },
    #[serde(rename_all = "camelCase")]
    AircraftGrounded {
        aircraft_id: String,
        registration: String,
        reason: String,
    },
    #[serde(rename_all = "camelCase")]
    DayEnded {
        /// Day index since campaign start.
        day: u32,
        revenue: f64,
        expenses: f64,
        profit: f64,
        passengers: u32,
        load_factor: f32,
        flights: u32,
    },
    /// Cash has gone negative — the player is one step from bankruptcy.
    #[serde(rename_all = "camelCase")]
    CashCritical { cash: f64 },
    #[serde(rename_all = "camelCase")]
    CommandRejected { reason: Rejection },
}
