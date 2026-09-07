//! The read model handed to the UI.
//!
//! This is deliberately a flat, self-contained value rather than a handle into
//! the world: the UI may run in a different thread (worker) or process
//! (Tauri IPC), and copying a few kilobytes per frame is far cheaper than the
//! synchronisation a shared view would need.

use crate::bridge_id::encode;
use crate::world::{AircraftStatus, World};
use serde::{Deserialize, Serialize};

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
    pub home_base: String,
    pub today: LedgerView,
    pub aircraft: Vec<AircraftView>,
    pub routes: Vec<RouteView>,
    /// The rivals, with yesterday's share of the market. Small enough to ride
    /// along with every snapshot - eight airlines, not eight hundred - and the
    /// player has no way to feel competition that is invisible.
    pub competitors: Vec<CompetitorView>,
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
    pub routes: u32,
    pub passengers_yesterday: u32,
    /// 0..=1 of yesterday's passengers across every airline, the player
    /// included.
    pub market_share: f32,
    pub bankrupt: bool,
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
    pub fn of(world: &World) -> Self {
        let date = world.date();
        Self {
            day: world.time.day(),
            minute_of_day: world.time.minute_of_day(),
            date: format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
            airline_name: world.airline.name.clone(),
            cash: world.airline.cash.units(),
            reputation: world.airline.reputation,
            home_base: world.airline.home_base.to_string(),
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
                        AircraftStatus::Maintenance { minutes_remaining } => {
                            ("maintenance", minutes_remaining)
                        }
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
                        routes: c.routes.len() as u32,
                        passengers_yesterday: c.passengers_yesterday,
                        market_share: if total == 0 {
                            0.0
                        } else {
                            c.passengers_yesterday as f32 / total as f32
                        },
                        bankrupt: c.bankrupt,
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

/// How many rivals fly a city pair, and what they charge on average.
fn rivals_on(
    world: &World,
    origin: crate::ids::AirportId,
    destination: crate::ids::AirportId,
) -> (u32, Option<f64>) {
    let matches = |a: crate::ids::AirportId, b: crate::ids::AirportId| {
        (a == origin && b == destination) || (a == destination && b == origin)
    };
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
