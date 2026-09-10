//! Everything the player can do. The UI never mutates the world directly — it
//! sends one of these and reads the resulting events and snapshot back.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Command {
    /// Advance the simulation. The UI decides how often to call this; the core
    /// has no clock of its own.
    #[serde(rename_all = "camelCase")]
    Tick { minutes: u32 },
    /// Run to the next midnight in one go — the "skip the day" button.
    SkipDay,

    #[serde(rename_all = "camelCase")]
    OpenRoute {
        origin: String,
        destination: String,
        /// Economy fare in whole currency units.
        price: f64,
        daily_frequency: u32,
    },
    #[serde(rename_all = "camelCase")]
    CloseRoute { route_id: String },
    #[serde(rename_all = "camelCase")]
    SetRoutePrice { route_id: String, price: f64 },
    #[serde(rename_all = "camelCase")]
    SetRouteFrequency {
        route_id: String,
        daily_frequency: u32,
    },

    #[serde(rename_all = "camelCase")]
    BuyAircraft { type_id: String },
    #[serde(rename_all = "camelCase")]
    SellAircraft { aircraft_id: String },
    #[serde(rename_all = "camelCase")]
    AssignAircraft {
        aircraft_id: String,
        route_id: String,
    },
    #[serde(rename_all = "camelCase")]
    UnassignAircraft { aircraft_id: String },
    #[serde(rename_all = "camelCase")]
    SendToMaintenance { aircraft_id: String },

    /// Takes people on. `role` is one of the `sim_econ::staff::Role` labels.
    /// Recruitment is paid up front, so building a roster is a decision with a
    /// price rather than a dial.
    #[serde(rename_all = "camelCase")]
    HireStaff { role: String, count: u32 },
    /// Lets people go, against severance. Cutting the payroll costs money
    /// today to save it tomorrow, which is what makes it a judgement.
    #[serde(rename_all = "camelCase")]
    FireStaff { role: String, count: u32 },

    /// Takes on gates at an airport, reserving movements a rival then cannot
    /// use. Paid for once up front and leased daily thereafter.
    #[serde(rename_all = "camelCase")]
    LeaseGates { airport: String, count: u32 },
    /// Gives gates back. The setup cost is not refunded - that is what makes
    /// taking them on a commitment.
    #[serde(rename_all = "camelCase")]
    ReleaseGates { airport: String, count: u32 },

    /// Builds maintenance bays at an airport. Paid for once, and owed for
    /// every day thereafter - a hangar is a building, not a subscription that
    /// can be paused.
    #[serde(rename_all = "camelCase")]
    BuildHangar { airport: String, bays: u32 },
    /// Closes bays again. Like a gate, nothing is refunded, and a bay with an
    /// aircraft in it cannot be closed out from under it.
    #[serde(rename_all = "camelCase")]
    CloseHangar { airport: String, bays: u32 },

    /// Sets what the airline spends on advertising a day. A standing order:
    /// it is owed every day until it is changed, and the brand it buys drains
    /// away again when it stops.
    #[serde(rename_all = "camelCase")]
    SetMarketingBudget { daily: f64 },

    /// Takes a job off the charter board and puts an aircraft on it. The
    /// aircraft has to be idle, crewed, off any route, and standing at the
    /// origin - there is no ferry flight.
    #[serde(rename_all = "camelCase")]
    AcceptCharter {
        charter_id: String,
        aircraft_id: String,
    },

    /// Fixes the price of a volume of fuel a day for a term. Take or pay:
    /// the volume is bought whether it is burned or not.
    #[serde(rename_all = "camelCase")]
    BuyFuelContract { litres_per_day: f64, days: u32 },

    /// Borrows against the fleet. The rate depends on how much of it is
    /// already mortgaged.
    #[serde(rename_all = "camelCase")]
    TakeLoan { amount: f64 },
    /// Pays down debt early, oldest loan first, saving the interest it would
    /// have cost.
    #[serde(rename_all = "camelCase")]
    RepayLoan { amount: f64 },
}

/// Why a command could not be carried out. Surfaced to the player as a toast,
/// never as a silent no-op.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Rejection {
    #[error("unknown entity: {id}")]
    #[serde(rename_all = "camelCase")]
    UnknownEntity { id: String },
    #[error("unknown airport: {code}")]
    #[serde(rename_all = "camelCase")]
    UnknownAirport { code: String },
    #[error("unknown aircraft type: {type_id}")]
    #[serde(rename_all = "camelCase")]
    UnknownAircraftType { type_id: String },
    #[error("not enough cash: need {needed}, have {available}")]
    #[serde(rename_all = "camelCase")]
    InsufficientFunds { needed: f64, available: f64 },
    #[error("aircraft is busy and cannot be reassigned right now")]
    AircraftBusy,
    #[error("origin and destination must differ")]
    DegenerateRoute,
    #[error("value out of range: {what}")]
    #[serde(rename_all = "camelCase")]
    OutOfRange { what: String },
    #[error("cannot borrow that much: limit is {limit}")]
    #[serde(rename_all = "camelCase")]
    CreditLimitExceeded { limit: f64 },
    #[error("nothing to repay")]
    NoDebt,
    #[error("{airport} is full: needs {needed} movements, {available} free")]
    #[serde(rename_all = "camelCase")]
    NoSlots {
        airport: String,
        needed: u32,
        available: u32,
    },
    #[error("{airport} has no spare capacity to lease: {available} gates free")]
    #[serde(rename_all = "camelCase")]
    NoGatesAvailable { airport: String, available: u32 },
    #[error("only {held} gates held at {airport}")]
    #[serde(rename_all = "camelCase")]
    NotThatManyGates { airport: String, held: u32 },
    #[error("{airport} has room for no more bays")]
    #[serde(rename_all = "camelCase")]
    NoHangarSpace { airport: String, available: u32 },
    #[error("only {held} bays can be closed at {airport}")]
    #[serde(rename_all = "camelCase")]
    NotThatManyBays { airport: String, held: u32 },
    #[error("the aircraft is at {at}, the job starts at {needed}")]
    #[serde(rename_all = "camelCase")]
    AircraftElsewhere { at: String, needed: String },
    #[error("{seats} seats will not carry {passengers} passengers")]
    #[serde(rename_all = "camelCase")]
    AircraftTooSmall { seats: u32, passengers: u32 },
    #[error("that charter is no longer on the board")]
    CharterGone,
    #[error("unknown staff role: {role}")]
    #[serde(rename_all = "camelCase")]
    UnknownRole { role: String },
    #[error("only {employed} employed, cannot let {count} go")]
    #[serde(rename_all = "camelCase")]
    NotThatManyEmployed { employed: u32, count: u32 },
}
