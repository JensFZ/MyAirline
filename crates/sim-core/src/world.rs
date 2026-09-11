//! The mutable game world. Everything the simulation may change lives here and
//! nowhere else; immutable game content (airports, aircraft types, demand
//! parameters) is loaded separately and only referenced from here.

use std::collections::BTreeMap;

use crate::ids::{AircraftId, AirportId, CharterId, RouteId};
use crate::money::Money;
use crate::rng::Rngs;
use crate::time::{Date, SimTime};
use serde::{Deserialize, Serialize};
use slotmap::SlotMap;

/// A loan being repaid.
///
/// A fixed daily annuity: every day part of it is interest and the rest
/// retires principal, so the debt actually goes away instead of hanging there.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Loan {
    pub principal: Money,
    pub outstanding: Money,
    /// Fixed for the life of the loan, set by the leverage at signing.
    pub annual_rate: f64,
    pub term_days: u32,
    pub taken_on_day: u32,
    pub daily_payment: Money,
}

impl Loan {
    pub fn is_settled(&self) -> bool {
        self.outstanding <= Money::ZERO
    }
}

/// A fixed-price supply agreement. A forward, not an option: the volume is
/// bought whether or not it is burned - see `crate::fuel`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelContract {
    pub litres_per_day: f64,
    pub price_per_litre: f64,
    pub days_remaining: u32,
}

/// What fuel costs today, and what it has been costing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelMarket {
    pub spot: f64,
    /// Closing prices, newest last, trimmed to two years - the same window the
    /// day ledger keeps, so the two charts cover the same history.
    pub history: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Airline {
    pub name: String,
    pub cash: Money,
    /// 0..=100. Drives the demand model's preference term.
    pub reputation: f32,
    /// 0..=100. What advertising has bought - see `crate::marketing`. Stored
    /// beside reputation and never confused with it: one is what flying with
    /// the airline is like, the other is whether anybody thought of it.
    pub brand: f32,
    /// What the airline spends on advertising a day. A standing order, not a
    /// purchase: it is owed every day until the player changes it.
    pub marketing_budget: Money,
    pub home_base: AirportId,
    pub loans: Vec<Loan>,
    /// Headcount by role. Only the numbers are stored: what they are required
    /// to be, what they cost and what happens when there are too few are all
    /// derived from the fleet and the content - see `sim_econ::staff`.
    pub staff: Staff,
    /// Gates held, by airport. A gate reserves movements the airport already
    /// has so a rival cannot take them; see `crate::slots`.
    ///
    /// A `BTreeMap` rather than a `HashMap` because it is serialised into the
    /// save and iterated when costs are booked, and both have to come out in
    /// the same order every run.
    pub gates: BTreeMap<AirportId, u32>,
    /// Maintenance bays built, by airport. A bay does not let the airline do
    /// anything it could not buy in; it does the same work in-house, for less
    /// and in less time - see `crate::hangars`.
    pub hangars: BTreeMap<AirportId, u32>,
    /// Fuel bought forward. Held as a list and treated as one pool at a
    /// volume-weighted price; see `crate::fuel`.
    pub fuel_contracts: Vec<FuelContract>,
}

/// People on the books.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Staff {
    pub pilots: u32,
    pub cabin: u32,
    pub technicians: u32,
    pub ground: u32,
}

impl Staff {
    pub fn of(&self, role: sim_econ::staff::Role) -> u32 {
        use sim_econ::staff::Role;
        match role {
            Role::Pilot => self.pilots,
            Role::Cabin => self.cabin,
            Role::Technician => self.technicians,
            Role::Ground => self.ground,
        }
    }

    pub fn set(&mut self, role: sim_econ::staff::Role, count: u32) {
        use sim_econ::staff::Role;
        match role {
            Role::Pilot => self.pilots = count,
            Role::Cabin => self.cabin = count,
            Role::Technician => self.technicians = count,
            Role::Ground => self.ground = count,
        }
    }

    pub fn total(&self) -> u32 {
        self.pilots + self.cabin + self.technicians + self.ground
    }
}

impl Airline {
    pub fn debt(&self) -> Money {
        self.loans
            .iter()
            .fold(Money::ZERO, |sum, loan| sum + loan.outstanding)
    }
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
    ///
    /// `in_house` records whether the airline's own bay is doing the work,
    /// because a bay is occupied for as long as the visit lasts and the
    /// occupancy has to survive a save. A bought-in visit blocks nothing.
    Maintenance {
        minutes_remaining: u32,
        in_house: bool,
    },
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
    /// The charter this aircraft is flying, if any. An aircraft is on a route
    /// or on a charter, never both.
    pub charter: Option<CharterId>,
    /// Whether a crew is rostered to it.
    ///
    /// Derived from the headcounts by `staff::recrew`, and stored rather than
    /// recomputed because dispatch asks the question every simulated minute.
    /// It is recomputed whenever the fleet, the network or the roster changes,
    /// and it is saved, so a loaded game does not fly a day uncrewed.
    pub crewed: bool,
}

/// Something the world is doing to the airlines, and for how long.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Incident {
    pub kind: IncidentKind,
    /// The airport affected, for a disruption.
    pub airport: Option<AirportId>,
    /// The city pair affected, for a surge. Always in sorted order, because a
    /// pair is a pair in both directions.
    pub pair: Option<(AirportId, AirportId)>,
    /// What it does, in the units of its kind: a share of movements lost, a
    /// share of demand added, or a signed share the fuel price moved by.
    pub severity: f32,
    pub started_day: u32,
    pub until_day: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IncidentKind {
    AirportDisrupted,
    FuelShock,
    DemandSurge,
}

/// One job on the charter board.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Charter {
    pub origin: AirportId,
    pub destination: AirportId,
    pub distance_km: f32,
    pub passengers: u32,
    pub fee: Money,
    /// Owed if the work is accepted and not delivered in time. What makes
    /// accepting a commitment rather than a free option.
    pub penalty: Money,
    pub posted_day: u32,
    /// The last day it can still be flown. Gone from the board after this.
    pub deadline_day: u32,
    pub state: CharterState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharterState {
    Offered,
    /// Taken, with the aircraft that is flying it. `delivered` flips when the
    /// group has been carried out; the aircraft then flies home, and the fee
    /// is paid when it lands.
    Accepted {
        aircraft: AircraftId,
        delivered: bool,
    },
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
    /// Litres burned today. Kept beside the money because a hedge is sized in
    /// litres and settled in litres, and deriving one from the other would
    /// mean dividing by a price that changes.
    pub fuel_litres: f64,
    /// Charter fees taken today. A memo: the money is already in `revenue`,
    /// and adding it again anywhere would double-count it. It is here so the
    /// finance screen can say how much of the takings came from work rather
    /// than from the schedule.
    pub charter_revenue: Money,
    /// Penalties for charters accepted and not delivered.
    pub charter_penalty: Money,
    pub crew_cost: Money,
    pub airport_fees: Money,
    pub maintenance_cost: Money,
    /// Gate leases. Owed whether the gate is used or not - that is what makes
    /// holding capacity a decision rather than free insurance.
    pub gate_cost: Money,
    /// Hangar bays: what building them cost, and what holding them costs each
    /// day. Kept apart from `maintenance_cost` on purpose - the whole question
    /// a base poses is whether the standing cost of the building is less than
    /// what it saves on the work, and one line containing both could never
    /// answer it.
    pub hangar_cost: Money,
    /// Advertising. The purest of the standing costs: it buys no aircraft, no
    /// room and no people, only the chance of being thought of.
    pub marketing_cost: Money,
    /// Salaries. The one operating line that is owed whether the fleet flies
    /// or not, which is what gives the airline a result to earn rather than
    /// only a margin to collect.
    pub staff_cost: Money,
    /// Interest paid on debt. A financing cost, so it sits below the operating
    /// result rather than inside it.
    pub interest_paid: Money,
    /// Debt retired today. Not a cost - it moves debt to equity - but it moves
    /// cash, so the reconciliation needs it.
    pub principal_repaid: Money,
    /// Cash borrowed today.
    pub borrowed: Money,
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
        self.fuel_cost
            + self.crew_cost
            + self.airport_fees
            + self.maintenance_cost
            + self.staff_cost
            + self.gate_cost
            + self.hangar_cost
            + self.marketing_cost
            + self.charter_penalty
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

    /// The day's actual change in cash, and the identity the finance screen
    /// puts in front of the player: what was earned, less what was invested,
    /// less what the debt cost, plus what was borrowed.
    pub fn cash_change(&self) -> Money {
        self.profit() - self.capex() - self.interest_paid - self.principal_repaid + self.borrowed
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
    /// What this airline has bought forward, if anything. One contract at a
    /// time: a rival hedges its burn or it does not, and a pool of overlapping
    /// agreements is bookkeeping nobody would ever see.
    pub fuel_hedge: Option<FuelContract>,
    /// 0..=100, bought exactly as the player's is. A rival that could not
    /// advertise would hand the player a lever nobody else had.
    pub brand: f32,
    pub cash: Money,
    pub loans: Vec<Loan>,
    pub routes: Vec<AiRoute>,
    /// Yesterday's traffic, for the market share the player sees.
    pub passengers_yesterday: u32,
    pub revenue_yesterday: Money,
    /// Gates held, by airport - the same holding the player takes on, on the
    /// same terms. Without this the player is the only airline that can
    /// reserve capacity, which is not a challenge but a handicap on everyone
    /// else; see `crate::slots`.
    pub gates: BTreeMap<AirportId, u32>,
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
    /// The charter board: work on offer and work in hand.
    pub charters: SlotMap<CharterId, Charter>,
    /// What the world is currently doing to everybody.
    pub incidents: Vec<Incident>,
    pub rngs: Rngs,
    pub competitors: Vec<Competitor>,
    /// Accumulates during the current day, reset at midnight.
    /// What fuel costs, for everybody.
    pub fuel: FuelMarket,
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
                // Enough for one aircraft and a working balance, not enough to
                // coast. The old 120 M covered the whole starter fleet twice
                // over, so the opening had no decision in it and the credit
                // system nothing to do.
                cash: Money::from_units(60_000_000),
                reputation: 50.0,
                brand: 0.0,
                marketing_budget: Money::ZERO,
                home_base,
                loans: Vec::new(),
                // Hired by `new_campaign` once the starter fleet exists, so
                // the opening roster matches what there is to fly.
                staff: Staff::default(),
                gates: BTreeMap::new(),
                hangars: BTreeMap::new(),
                fuel_contracts: Vec::new(),
            },
            aircraft: SlotMap::with_key(),
            routes: SlotMap::with_key(),
            charters: SlotMap::with_key(),
            incidents: Vec::new(),
            rngs: Rngs::new(seed),
            competitors: Vec::new(),
            // Filled in by `new_campaign`, which has the content the starting
            // price comes from.
            fuel: FuelMarket {
                spot: 0.0,
                history: Vec::new(),
            },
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
