//! The mutable game world. Everything the simulation may change lives here and
//! nowhere else; immutable game content (airports, aircraft types, demand
//! parameters) is loaded separately and only referenced from here.

use crate::ids::{AircraftId, AirportId, RouteId};
use crate::money::Money;
use crate::rng::Rngs;
use crate::time::{Date, SimTime};
use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Airline {
    pub name: String,
    pub cash: Money,
    /// 0..=100. Drives the demand model's preference term.
    pub reputation: f32,
    pub home_base: AirportId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AircraftStatus {
    /// On the ground at `location`, available for assignment.
    Idle,
    /// Flying a leg of its assigned route.
    ///
    /// The endpoints and the leg's full duration are carried here rather than
    /// re-derived by the reader: the live map needs a position every frame, and
    /// a UI that recomputed block times from distance and cruise speed would be
    /// a second, silently diverging copy of the flight rules.
    InFlight {
        minutes_remaining: u32,
        total_minutes: u32,
        from: AirportId,
        to: AirportId,
    },
    /// Turnaround between legs.
    Turnaround { minutes_remaining: u32 },
    /// Out of service until the maintenance work is done.
    Maintenance { minutes_remaining: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aircraft {
    /// Registration shown in the UI, e.g. "D-ABCD".
    pub registration: String,
    /// Key into the aircraft type table in content.
    pub type_id: String,
    pub seats: u32,
    /// Block speed in km/h, used for leg duration.
    pub cruise_kmh: f32,
    /// Litres of fuel per kilometre at typical load.
    pub fuel_per_km: f32,
    /// 0..=100. Falls with use, restored by maintenance.
    pub condition: f32,
    pub location: AirportId,
    pub status: AircraftStatus,
    pub route: Option<RouteId>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Route {
    pub origin: AirportId,
    pub destination: AirportId,
    pub distance_km: f32,
    /// Ticket price for the economy cabin; other cabins are multiples of it.
    pub price: Money,
    /// Round trips per day the player wants flown on this route.
    pub daily_frequency: u32,
    pub active: bool,

    // --- per-day working state, reset at midnight ---
    /// Legs already flown today.
    pub flights_today: u32,
    /// Legs still to fly today, fixed at midnight from frequency and fleet.
    pub departures_planned_today: u32,
    /// Passengers the demand model gave this route today, drawn down by each
    /// departure. Held here rather than recomputed per flight so a route's
    /// daily traffic cannot be inflated by flying more legs than planned.
    pub pax_pool: u32,
    /// Passengers already flown today, so a mid-day replan can subtract them
    /// instead of handing the route a fresh full-day allowance.
    pub pax_carried_today: u32,
}

/// Rolled up at the end of every simulated day and handed to the UI as the
/// day report.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DayLedger {
    pub revenue: Money,
    pub fuel_cost: Money,
    pub crew_cost: Money,
    pub airport_fees: Money,
    pub maintenance_cost: Money,
    /// Cash spent on aircraft. Kept out of `profit()` because buying a fleet
    /// is investment, not an operating cost - but without it the cash balance
    /// cannot be reconciled against the result, which is exactly what a
    /// finance screen is for.
    pub aircraft_bought: Money,
    /// Cash received for aircraft sold.
    pub aircraft_sold: Money,
    pub flights_completed: u32,
    pub passengers: u32,
    pub seats_offered: u32,
}

impl DayLedger {
    pub fn expenses(&self) -> Money {
        self.fuel_cost + self.crew_cost + self.airport_fees + self.maintenance_cost
    }

    /// Operating result: what the airline earned by flying, before
    /// investment.
    pub fn profit(&self) -> Money {
        self.revenue - self.expenses()
    }

    /// Net investment in the fleet - positive when buying, negative when the
    /// day's sales outweighed the purchases.
    pub fn capex(&self) -> Money {
        self.aircraft_bought - self.aircraft_sold
    }

    /// The day's actual change in cash. `profit() - capex()` by construction,
    /// which is the identity the finance screen shows the player.
    pub fn cash_change(&self) -> Money {
        self.profit() - self.capex()
    }

    pub fn load_factor(&self) -> f32 {
        if self.seats_offered == 0 {
            0.0
        } else {
            self.passengers as f32 / self.seats_offered as f32
        }
    }
}

/// One route flown by a rival airline.
///
/// Capacity rather than aircraft: a rival's fleet is a number of seats a day,
/// not entities moving on the map. It still pays real fuel, crew and airport
/// charges, computed with the same functions the player's flights use.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiRoute {
    pub origin: AirportId,
    pub destination: AirportId,
    pub distance_km: f32,
    pub price: Money,
    /// Key into the aircraft type table; drives seats, cost and weight.
    pub type_id: String,
    pub seats: u32,
    /// Round trips a day.
    pub daily_frequency: u32,
    pub opened_day: u32,
    /// Passengers allocated to this route today.
    pub pax_today: u32,
    // --- rolling totals since the last strategy review ---
    pub window_profit: Money,
    pub window_passengers: u32,
    pub window_seats: u32,
}

impl AiRoute {
    /// Seats offered across the day, both directions.
    pub fn daily_seats(&self) -> u32 {
        self.seats * self.daily_frequency * 2
    }
}

/// A rival airline.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Competitor {
    pub name: String,
    pub personality: sim_ai::Personality,
    pub base: AirportId,
    /// 0..=100, moves with load factor exactly as the player's does.
    pub reputation: f32,
    pub cash: Money,
    pub routes: Vec<AiRoute>,
    /// Yesterday's traffic, for the market share the player sees.
    pub passengers_yesterday: u32,
    pub revenue_yesterday: Money,
    /// A bankrupt airline keeps its name and its record but stops flying.
    pub bankrupt: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    pub time: SimTime,
    pub start_date: Date,
    pub airline: Airline,
    pub aircraft: SlotMap<AircraftId, Aircraft>,
    pub routes: SlotMap<RouteId, Route>,
    pub rngs: Rngs,
    pub competitors: Vec<Competitor>,
    /// Accumulates during the current day, reset at midnight.
    pub today: DayLedger,
    /// Kept for the UI's trend charts; trimmed to the last two years.
    pub history: Vec<DayLedger>,
}

impl World {
    pub fn new(airline_name: String, home_base: AirportId, start_date: Date, seed: u64) -> Self {
        Self {
            time: SimTime(0),
            start_date,
            airline: Airline {
                name: airline_name,
                cash: Money::from_units(120_000_000),
                reputation: 50.0,
                home_base,
            },
            aircraft: SlotMap::with_key(),
            routes: SlotMap::with_key(),
            rngs: Rngs::new(seed),
            competitors: Vec::new(),
            today: DayLedger::default(),
            history: Vec::new(),
        }
    }

    pub fn date(&self) -> Date {
        self.start_date.plus_days(self.time.day())
    }

    pub fn aircraft_on_route(
        &self,
        route: RouteId,
    ) -> impl Iterator<Item = (AircraftId, &Aircraft)> {
        self.aircraft
            .iter()
            .filter(move |(_, ac)| ac.route == Some(route))
    }
}
