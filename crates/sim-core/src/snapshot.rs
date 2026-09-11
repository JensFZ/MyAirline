//! The read model handed to the UI.
//!
//! This is deliberately a flat, self-contained value rather than a handle into
//! the world: the UI may run in a different thread (worker) or process
//! (Tauri IPC), and copying a few kilobytes per frame is far cheaper than the
//! synchronisation a shared view would need.

use crate::bridge_id::encode;
use crate::world::{AircraftStatus, World};
use serde::{Deserialize, Serialize};
use sim_content::Content;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub day: u32,
    pub minute_of_day: u32,
    /// ISO date, ready to format in the UI's locale.
    pub date: String,
    pub airline_name: String,
    pub cash: f64,
    pub reputation: f32,
    /// 0..=100, and what it costs to keep it there. `brand_target` is where
    /// the current budget leads, which is the number that makes the budget a
    /// decision rather than a guess.
    pub brand: f32,
    pub brand_target: f32,
    pub marketing_budget: f64,
    /// Daily spend that would buy half of what money can buy, at this size.
    pub marketing_reach_cost: f64,
    pub home_base: String,
    /// What fuel costs today, and what it has cost - trimmed to half a year,
    /// which is as much as any chart on a management screen can show.
    pub fuel_spot: f64,
    pub fuel_history: Vec<f64>,
    /// Litres a day the airline has been burning lately, and what it would
    /// burn if everything flew as scheduled. Both, because the gap between
    /// them is the trap: a take-or-pay hedge sized on the plan buys the
    /// difference every day and pours it away.
    pub fuel_burn_recent: f64,
    pub fuel_burn_planned: f64,
    pub fuel_contracts: Vec<FuelContractView>,
    pub fuel_quotes: Vec<FuelQuoteView>,
    /// The charter board.
    pub charters: Vec<CharterView>,
    /// What the world is doing today.
    pub incidents: Vec<IncidentView>,
    pub today: LedgerView,
    pub aircraft: Vec<AircraftView>,
    pub routes: Vec<RouteView>,
    /// The rivals, with yesterday's share of the market. Small enough to ride
    /// along with every snapshot - eight airlines, not eight hundred - and the
    /// player has no way to feel competition that is invisible.
    pub competitors: Vec<CompetitorView>,
    /// The roster, one entry per role.
    pub staff: Vec<StaffRoleView>,
    /// Aircraft on the ground for want of a crew. The number that tells the
    /// player the payroll is not merely expensive but binding.
    pub uncrewed_aircraft: u32,
    /// Airport capacity, for every airport in the catalogue. Twenty-four
    /// entries, so it rides along rather than needing a request of its own -
    /// and the route dialogue needs it before the player picks a pair, not
    /// after.
    pub airports: Vec<AirportSlotView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct CompetitorView {
    pub name: String,
    /// One of the `sim_ai::Personality` variants.
    pub personality: String,
    pub base: String,
    pub reputation: f32,
    /// What this airline has advertised its way to. Worth sending: a rival
    /// that is better known than the player is a reason the player is losing
    /// passengers without losing on price.
    pub brand: f32,
    pub routes: u32,
    pub passengers_yesterday: u32,
    /// 0..=1 of yesterday's passengers across every airline, the player
    /// included.
    pub market_share: f32,
    pub bankrupt: bool,
    /// How many of the player's active routes this airline also flies.
    ///
    /// The one number that turns a rival from a name in a table into
    /// something the player has to answer. It is counted here rather than
    /// sent as a route list: eight airlines with twenty routes each would put
    /// a hundred and sixty entries into every snapshot, at up to sixteen
    /// snapshots a second, to answer a question that is one integer wide.
    pub contested_routes: u32,
}

/// What one airport's apron looks like today.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AirportSlotView {
    pub code: String,
    /// Movements a day the airport can handle, departures and arrivals
    /// counted separately.
    pub capacity: u32,
    /// Movements every airline is using, the player included.
    pub used: u32,
    /// Of those, the player's own.
    pub mine: u32,
    /// Gates the player holds here, and the movements they reserve.
    pub gates: u32,
    pub reserved: u32,
    /// Movements the other airlines hold and are not yet flying. Room that is
    /// neither in use nor on offer - the player is told which, because "no
    /// space" and "somebody got there first" are different answers.
    pub reserved_by_rivals: u32,
    /// Gates still on offer. Zero once the airport is spoken for - a gate
    /// cannot be leased out from under an airline that is already flying.
    pub leasable: u32,
    /// What one more gate would cost to take on, and to hold for a day.
    pub gate_setup_cost: f64,
    pub gate_daily_cost: f64,

    /// Maintenance bays built here, and how many have an aircraft in them
    /// right now. A bay in use is not available to the next arrival, which is
    /// the whole reason the second number is worth sending.
    pub hangar_bays: u32,
    pub bays_in_use: u32,
    /// Bays the airport still has room for. Larger airports allow more.
    pub buildable_bays: u32,
    /// What one more bay would cost to build, and to hold for a day.
    pub bay_build_cost: f64,
    pub bay_daily_cost: f64,
}

/// One fixed-price supply agreement the airline holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct FuelContractView {
    pub litres_per_day: f64,
    pub price_per_litre: f64,
    pub days_remaining: u32,
}

/// What a supplier is asking today for a given term.
///
/// Quoted here rather than left to the UI to work out: the premium curve is
/// the product being sold, and a second copy of it in the front end would be
/// one that could disagree with the price the command actually charges.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct FuelQuoteView {
    pub days: u32,
    pub price_per_litre: f64,
}

/// Something the world is doing, as the player sees it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct IncidentView {
    /// One of `AirportDisrupted`, `FuelShock`, `DemandSurge`.
    pub kind: String,
    /// The airport code, or the two of a city pair joined by a dash. Codes
    /// rather than sentences: the front end writes the German.
    pub place: String,
    /// Share of movements lost, demand added, or the signed fuel move.
    pub severity: f32,
    pub days_left: u32,
    /// Whether the player's own network touches it. The difference between
    /// news and a problem.
    pub affects_me: bool,
}

/// One job on the charter board, as the player sees it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct CharterView {
    pub id: String,
    pub origin: String,
    pub destination: String,
    pub distance_km: f32,
    pub passengers: u32,
    pub fee: f64,
    /// Owed if it is accepted and not delivered in time.
    pub penalty: f64,
    /// Days left to fly it, counting today.
    pub days_left: u32,
    /// The aircraft flying it, if it has been taken on.
    pub aircraft_id: Option<String>,
    /// Whether the group has been carried out and the aircraft is on its way
    /// home. Half a job done still pays nothing.
    pub delivered: bool,
    /// Aircraft that could fly it right now: idle, crewed, off any route,
    /// standing at the origin and big enough. Worked out here because the
    /// answer needs the leg checks and the apron, and a second copy of those
    /// in the front end would be one that could disagree.
    pub ready_aircraft: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct StaffRoleView {
    /// One of the `sim_ai`-style role labels: Pilot, Cabin, Technician,
    /// Ground. The same string `HireStaff` and `FireStaff` take.
    pub role: String,
    pub employed: u32,
    /// What the current fleet and network need. Derived, never stored.
    pub required: u32,
    pub daily_salary: f64,
    /// What this role costs per day at the current headcount.
    pub daily_cost: f64,
    /// One-off cost of taking one more person on, and of letting one go.
    pub hire_cost: f64,
    pub fire_cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LedgerView {
    pub revenue: f64,
    pub expenses: f64,
    pub profit: f64,
    pub passengers: u32,
    pub seats_offered: u32,
    pub load_factor: f32,
    pub flights_completed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AircraftView {
    pub id: String,
    pub registration: String,
    pub type_id: String,
    pub seats: u32,
    pub condition: f32,
    pub location: String,
    pub status: String,
    /// Minutes left in the current status; 0 when idle.
    pub status_minutes: u32,
    pub route_id: Option<String>,
    /// Where the current leg started; `None` unless in flight.
    pub leg_origin: Option<String>,
    /// Where it is heading; `None` unless in flight.
    pub leg_destination: Option<String>,
    /// 0..=1 along the current leg. The live map interpolates the position
    /// from this, so it is the sim that decides where an aircraft is, not the
    /// renderer.
    pub leg_progress: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RouteView {
    pub id: String,
    pub origin: String,
    pub destination: String,
    pub distance_km: f32,
    pub price: f64,
    pub daily_frequency: u32,
    pub active: bool,
    pub assigned_aircraft: u32,
    /// Rival airlines flying the same city pair. The single most actionable
    /// number on the route list once competitors exist.
    pub competing_offers: u32,
    /// What those rivals charge on average, if any are there.
    pub competing_price: Option<f64>,
}

impl Snapshot {
    /// Takes content because the roster is entirely derived: what each role
    /// is required to be, what it costs and what hiring one more would cost
    /// are all read out of the parameters rather than stored in the world.
    pub fn of(world: &World, content: &Content) -> Self {
        let date = world.date();
        Self {
            day: world.time.day(),
            minute_of_day: world.time.minute_of_day(),
            date: format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
            airline_name: world.airline.name.clone(),
            cash: world.airline.cash.units(),
            reputation: world.airline.reputation,
            brand: world.airline.brand,
            brand_target: crate::marketing::target(world, content),
            marketing_budget: world.airline.marketing_budget.units(),
            marketing_reach_cost: crate::marketing::reach_cost(world, content),
            home_base: world.airline.home_base.to_string(),
            fuel_spot: world.fuel.spot,
            fuel_history: {
                let history = &world.fuel.history;
                history[history.len().saturating_sub(180)..].to_vec()
            },
            fuel_burn_recent: crate::fuel::recent_burn(world, content),
            fuel_burn_planned: crate::fuel::planned_burn(world, content),
            fuel_contracts: world
                .airline
                .fuel_contracts
                .iter()
                .map(|contract| FuelContractView {
                    litres_per_day: contract.litres_per_day,
                    price_per_litre: contract.price_per_litre,
                    days_remaining: contract.days_remaining,
                })
                .collect(),
            fuel_quotes: [30u32, 90, 180, 365]
                .into_iter()
                .filter(|days| *days <= content.economy.fuel.max_contract_days)
                .map(|days| FuelQuoteView {
                    days,
                    price_per_litre: content.economy.fuel.contract_price(world.fuel.spot, days),
                })
                .collect(),
            incidents: world
                .incidents
                .iter()
                .map(|incident| {
                    let mine = match (incident.airport, incident.pair) {
                        (Some(airport), _) => {
                            crate::slots::player_usage(world).contains_key(&airport)
                        }
                        (_, Some((a, b))) => world.routes.iter().any(|(_, route)| {
                            route.active
                                && ((route.origin == a && route.destination == b)
                                    || (route.origin == b && route.destination == a))
                        }),
                        // A fuel shock is everybody's business.
                        _ => true,
                    };
                    IncidentView {
                        kind: format!("{:?}", incident.kind),
                        place: crate::incidents::describe_where(incident),
                        severity: incident.severity,
                        days_left: incident.until_day.saturating_sub(world.time.day()),
                        affects_me: mine,
                    }
                })
                .collect(),
            charters: world
                .charters
                .iter()
                .map(|(id, charter)| {
                    let (aircraft_id, delivered) = match charter.state {
                        crate::world::CharterState::Offered => (None, false),
                        crate::world::CharterState::Accepted {
                            aircraft,
                            delivered,
                        } => (Some(encode(aircraft)), delivered),
                    };
                    CharterView {
                        id: encode(id),
                        origin: charter.origin.to_string(),
                        destination: charter.destination.to_string(),
                        distance_km: charter.distance_km,
                        passengers: charter.passengers,
                        fee: charter.fee.units(),
                        penalty: charter.penalty.units(),
                        days_left: charter.deadline_day.saturating_sub(world.time.day()),
                        aircraft_id,
                        delivered,
                        ready_aircraft: if matches!(
                            charter.state,
                            crate::world::CharterState::Offered
                        ) {
                            world
                                .aircraft
                                .keys()
                                .filter(|aircraft| {
                                    crate::charter::check(world, content, charter, *aircraft)
                                        .is_ok()
                                })
                                .map(encode)
                                .collect()
                        } else {
                            Vec::new()
                        },
                    }
                })
                .collect(),
            today: LedgerView {
                revenue: world.today.revenue.units(),
                expenses: world.today.expenses().units(),
                profit: world.today.profit().units(),
                passengers: world.today.passengers,
                seats_offered: world.today.seats_offered,
                load_factor: world.today.load_factor(),
                flights_completed: world.today.flights_completed,
            },
            aircraft: world
                .aircraft
                .iter()
                .map(|(id, ac)| {
                    let (status, minutes) = match ac.status {
                        AircraftStatus::Idle => ("idle", 0),
                        AircraftStatus::InFlight {
                            minutes_remaining, ..
                        } => ("inFlight", minutes_remaining),
                        AircraftStatus::Turnaround { minutes_remaining } => {
                            ("turnaround", minutes_remaining)
                        }
                        AircraftStatus::Maintenance {
                            minutes_remaining, ..
                        } => ("maintenance", minutes_remaining),
                    };
                    let (leg_origin, leg_destination, leg_progress) = match ac.status {
                        AircraftStatus::InFlight {
                            minutes_remaining,
                            total_minutes,
                            from,
                            to,
                        } => {
                            let flown = total_minutes.saturating_sub(minutes_remaining);
                            let progress = if total_minutes == 0 {
                                1.0
                            } else {
                                flown as f32 / total_minutes as f32
                            };
                            (Some(from.to_string()), Some(to.to_string()), progress)
                        }
                        _ => (None, None, 0.0),
                    };
                    AircraftView {
                        id: encode(id),
                        registration: ac.registration.clone(),
                        type_id: ac.type_id.clone(),
                        seats: ac.seats,
                        condition: ac.condition,
                        location: ac.location.to_string(),
                        status: status.to_string(),
                        status_minutes: minutes,
                        route_id: ac.route.map(encode),
                        leg_origin,
                        leg_destination,
                        leg_progress,
                    }
                })
                .collect(),
            competitors: {
                let total: u32 = world.history.last().map(|d| d.passengers).unwrap_or(0)
                    + world
                        .competitors
                        .iter()
                        .map(|c| c.passengers_yesterday)
                        .sum::<u32>();
                world
                    .competitors
                    .iter()
                    .map(|c| CompetitorView {
                        name: c.name.clone(),
                        personality: c.personality.label().to_string(),
                        base: c.base.to_string(),
                        reputation: c.reputation,
                        brand: c.brand,
                        routes: c.routes.len() as u32,
                        passengers_yesterday: c.passengers_yesterday,
                        market_share: if total == 0 {
                            0.0
                        } else {
                            c.passengers_yesterday as f32 / total as f32
                        },
                        bankrupt: c.bankrupt,
                        contested_routes: world
                            .routes
                            .iter()
                            .filter(|(_, route)| route.active)
                            .filter(|(_, route)| {
                                c.routes.iter().any(|rival| {
                                    same_pair(
                                        rival.origin,
                                        rival.destination,
                                        route.origin,
                                        route.destination,
                                    )
                                })
                            })
                            .count() as u32,
                    })
                    .collect()
            },
            staff: {
                let required = crate::staff::requirement(world, content);
                let params = &content.economy.staff;
                sim_econ::staff::Role::ALL
                    .iter()
                    .map(|&role| {
                        let employed = world.airline.staff.of(role);
                        StaffRoleView {
                            role: role.label().to_string(),
                            employed,
                            required: required.of(role),
                            daily_salary: role.daily_salary(params),
                            daily_cost: employed as f64 * role.daily_salary(params),
                            hire_cost: sim_econ::staff::recruitment_cost(role, 1, params),
                            fire_cost: sim_econ::staff::severance_cost(role, 1, params),
                        }
                    })
                    .collect()
            },
            uncrewed_aircraft: crate::staff::uncrewed(world),
            airports: {
                let used = crate::slots::usage(world);
                let mine = crate::slots::player_usage(world);
                content
                    .airports()
                    .map(|airport| {
                        let id = crate::ids::AirportId::new(&airport.code);
                        AirportSlotView {
                            code: airport.code.clone(),
                            capacity: airport.daily_slots,
                            used: used.get(&id).copied().unwrap_or(0),
                            mine: mine.get(&id).copied().unwrap_or(0),
                            gates: world.airline.gates.get(&id).copied().unwrap_or(0),
                            reserved: crate::slots::reserved(
                                world,
                                content,
                                crate::slots::Holder::Player,
                                id,
                            ),
                            reserved_by_rivals: crate::slots::reserved_by_others(
                                world,
                                content,
                                crate::slots::Holder::Player,
                                id,
                            ),
                            leasable: crate::slots::leasable_gates(
                                world,
                                content,
                                crate::slots::Holder::Player,
                                id,
                            ),
                            gate_setup_cost: content.economy.gates.setup_cost(airport.catchment),
                            gate_daily_cost: content.economy.gates.daily_lease(airport.catchment),
                            hangar_bays: crate::hangars::bays(world, id),
                            bays_in_use: crate::hangars::occupied(world, id),
                            buildable_bays: crate::hangars::buildable(world, content, id),
                            bay_build_cost: content.economy.hangars.build_cost(airport.catchment),
                            bay_daily_cost: content.economy.hangars.daily_upkeep(airport.catchment),
                        }
                    })
                    .collect()
            },
            routes: world
                .routes
                .iter()
                .map(|(id, route)| RouteView {
                    id: encode(id),
                    origin: route.origin.to_string(),
                    destination: route.destination.to_string(),
                    distance_km: route.distance_km,
                    price: route.price.units(),
                    daily_frequency: route.daily_frequency,
                    active: route.active,
                    assigned_aircraft: world.aircraft_on_route(id).count() as u32,
                    competing_offers: rivals_on(world, route.origin, route.destination).0,
                    competing_price: rivals_on(world, route.origin, route.destination).1,
                })
                .collect(),
        }
    }
}

/// Whether two routes are the same city pair. Direction does not matter: a
/// route EDDF-EDDH and one EDDH-EDDF compete for the same travellers.
fn same_pair(
    a: crate::ids::AirportId,
    b: crate::ids::AirportId,
    c: crate::ids::AirportId,
    d: crate::ids::AirportId,
) -> bool {
    (a == c && b == d) || (a == d && b == c)
}

/// How many rivals fly a city pair, and what they charge on average.
fn rivals_on(
    world: &World,
    origin: crate::ids::AirportId,
    destination: crate::ids::AirportId,
) -> (u32, Option<f64>) {
    let matches =
        |a: crate::ids::AirportId, b: crate::ids::AirportId| same_pair(a, b, origin, destination);
    let mut count = 0u32;
    let mut total = 0.0;
    for airline in &world.competitors {
        for route in &airline.routes {
            if matches(route.origin, route.destination) {
                count += 1;
                total += route.price.units();
            }
        }
    }
    if count == 0 {
        (0, None)
    } else {
        (count, Some(total / count as f64))
    }
}

#[cfg(test)]
mod tests {
    use crate::command::Command;
    use crate::ids::AirportId;
    use crate::sim::new_campaign;
    use crate::time::Date;
    use sim_content::Content;

    fn campaign() -> crate::sim::Sim {
        new_campaign(
            "Condor Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            7,
            Content::embedded().unwrap(),
        )
        .unwrap()
    }

    /// The count the competition screen is built on. It has to be the pair,
    /// not the direction: a rival flying EDDH-EDDF is on the player's
    /// EDDF-EDDH route, and telling the player otherwise would be worse than
    /// telling them nothing.
    #[test]
    fn a_rival_on_the_same_pair_counts_as_contested_either_way() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 2,
        });

        let before: u32 = sim
            .snapshot()
            .competitors
            .iter()
            .map(|c| c.contested_routes)
            .sum();

        // Point the first rival's first route at the same pair, reversed.
        let world = sim.world_mut();
        assert!(!world.competitors.is_empty());
        assert!(
            !world.competitors[0].routes.is_empty(),
            "the seeded rival should already fly something"
        );
        world.competitors[0].routes[0].origin = AirportId::new("EDDH");
        world.competitors[0].routes[0].destination = AirportId::new("EDDF");

        let after = sim.snapshot();
        assert_eq!(
            after.competitors[0].contested_routes, 1,
            "the reversed pair was not recognised"
        );
        assert!(
            after
                .competitors
                .iter()
                .map(|c| c.contested_routes)
                .sum::<u32>()
                > before
        );
    }

    #[test]
    fn a_closed_route_is_not_contested() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 2,
        });
        let world = sim.world_mut();
        world.competitors[0].routes[0].origin = AirportId::new("EDDF");
        world.competitors[0].routes[0].destination = AirportId::new("EDDH");
        assert_eq!(sim.snapshot().competitors[0].contested_routes, 1);

        let route_id = sim.snapshot().routes[0].id.clone();
        sim.apply(Command::CloseRoute { route_id });
        assert_eq!(
            sim.snapshot().competitors[0].contested_routes,
            0,
            "a route the player has closed is not contested"
        );
    }
}
