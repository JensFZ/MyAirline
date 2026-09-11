//! Things that happen to an airline.
//!
//! Every other system in this game is something the player decides. This one
//! is what the world decides, and the point of it is not to add noise: each
//! kind of incident gives a lever that already exists a reason to have been
//! pulled.
//!
//! * An **airport disruption** - weather, ash, a strike on the ramp - takes a
//!   share of the movements at one airport away from everybody. It is the case
//!   for a network that does not run everything through one hub, and it is the
//!   day a gate lease and a charter deadline both stop being abstract.
//! * A **fuel shock** moves the spot price hard in one go. It is what a hedge
//!   is *for*: measured without shocks, fixing a price was insurance that
//!   priced like insurance, and nothing more.
//! * A **demand surge** on a city pair - a fair, a final, a festival - is
//!   traffic that only an airline with a spare aircraft can carry.
//!
//! Nothing here writes prose. An incident is data, and the front end says it
//! in German, the same way every other view does.

use crate::ids::AirportId;
use crate::rng::Stream;
use crate::world::{Incident, IncidentKind, World};
use sim_content::Content;

/// How much of an airport's capacity is usable today: 1.0 normally, less while
/// it is disrupted, and never below zero.
///
/// Several disruptions at one airport multiply rather than add, so two half
/// closures leave a quarter rather than nothing.
pub fn capacity_factor(world: &World, airport: AirportId) -> f32 {
    let mut factor = 1.0;
    for incident in &world.incidents {
        if let IncidentKind::AirportDisrupted = incident.kind {
            if incident.airport == Some(airport) {
                factor *= 1.0 - incident.severity.clamp(0.0, 1.0);
            }
        }
    }
    factor.clamp(0.0, 1.0)
}

/// Whether this airport is disrupted at all - the cheap check dispatch makes
/// on every departure.
pub fn disrupted(world: &World, airport: AirportId) -> bool {
    world.incidents.iter().any(|incident| {
        matches!(incident.kind, IncidentKind::AirportDisrupted) && incident.airport == Some(airport)
    })
}

/// What today's demand on a city pair is multiplied by.
pub fn demand_factor(world: &World, a: AirportId, b: AirportId) -> f64 {
    let mut factor = 1.0;
    for incident in &world.incidents {
        if let IncidentKind::DemandSurge = incident.kind {
            if incident.pair == Some(ordered(a, b)) {
                factor *= 1.0 + incident.severity as f64;
            }
        }
    }
    factor
}

/// City pairs are unordered: a surge between two cities is a surge in both
/// directions.
fn ordered(a: AirportId, b: AirportId) -> (AirportId, AirportId) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Where an incident applies, as the one string a view needs. Codes, not
/// prose: the front end turns "EDDF" into "Frankfurt" and the kind into a
/// sentence.
pub fn describe_where(incident: &Incident) -> String {
    match (incident.airport, incident.pair) {
        (Some(airport), _) => airport.to_string(),
        (_, Some((a, b))) => format!("{a}-{b}"),
        _ => String::new(),
    }
}

/// Retires what has run its course and rolls for something new.
///
/// Returns the incidents that started and the ones that ended, so the day can
/// report them; the caller turns them into events.
pub fn end_day(world: &mut World, content: &Content) -> (Vec<Incident>, Vec<Incident>) {
    let today = world.time.day();
    let mut ended = Vec::new();
    world.incidents.retain(|incident| {
        if incident.until_day <= today {
            ended.push(incident.clone());
            false
        } else {
            true
        }
    });

    let mut began = Vec::new();
    let params = &content.economy.incidents;

    if world
        .rngs
        .chance(Stream::Events, params.airport_chance as f32)
    {
        if let Some(incident) = airport_disruption(world, content) {
            began.push(incident);
        }
    }
    if world.rngs.chance(Stream::Events, params.fuel_chance as f32) {
        began.push(fuel_shock(world, content));
    }
    if world
        .rngs
        .chance(Stream::Events, params.demand_chance as f32)
    {
        if let Some(incident) = demand_surge(world, content) {
            began.push(incident);
        }
    }

    for incident in &began {
        world.incidents.push(incident.clone());
    }
    (began, ended)
}

/// Somewhere with traffic, so a closure is felt rather than merely announced.
///
/// Weighted toward the airports the player actually uses - not to pick on the
/// player, but because an incident at an airport nobody serves is a line in a
/// feed and nothing else.
fn airport_disruption(world: &mut World, content: &Content) -> Option<Incident> {
    let params = &content.economy.incidents;
    let mut candidates: Vec<AirportId> =
        crate::slots::player_usage(world).keys().copied().collect();
    if candidates.is_empty() {
        candidates.push(world.airline.home_base);
    }
    // And sometimes somewhere else entirely, so the world does not revolve
    // around the player's network.
    if world.rngs.chance(Stream::Events, 0.35) {
        let airports: Vec<AirportId> = content
            .airports()
            .map(|airport| AirportId::new(&airport.code))
            .collect();
        if !airports.is_empty() {
            let pick = world
                .rngs
                .gen_range_f32(Stream::Events, 0.0, airports.len() as f32)
                as usize;
            candidates = vec![airports[pick % airports.len()]];
        }
    }
    let pick = world
        .rngs
        .gen_range_f32(Stream::Events, 0.0, candidates.len() as f32) as usize;
    let airport = candidates[pick % candidates.len()];
    let severity = world.rngs.gen_range_f32(
        Stream::Events,
        params.airport_severity_min,
        params.airport_severity_max,
    );
    let days = world.rngs.gen_range_f32(
        Stream::Events,
        params.airport_days_min as f32,
        params.airport_days_max as f32,
    ) as u32;
    Some(Incident {
        kind: IncidentKind::AirportDisrupted,
        airport: Some(airport),
        pair: None,
        severity,
        started_day: world.time.day(),
        until_day: world.time.day() + days.max(1),
    })
}

/// A jump in the price of fuel, up or down.
///
/// Applied to the spot price as an impulse rather than carried as state: the
/// market's own mean reversion pulls it back over the following weeks, which
/// is exactly what a shock looks like from an airline's chair.
fn fuel_shock(world: &mut World, content: &Content) -> Incident {
    let params = &content.economy.incidents;
    let up = world
        .rngs
        .chance(Stream::Events, params.fuel_up_share as f32);
    let size = world
        .rngs
        .gen_range_f32(Stream::Events, params.fuel_size_min, params.fuel_size_max);
    let factor = if up { 1.0 + size } else { 1.0 - size };
    world.fuel.spot = sim_econ::fuel::clamp(world.fuel.spot * factor as f64, &content.economy.fuel);
    Incident {
        kind: IncidentKind::FuelShock,
        airport: None,
        pair: None,
        // Signed: the sign is the whole story, and a view that could not tell
        // a spike from a collapse would be worse than useless.
        severity: if up { size } else { -size },
        started_day: world.time.day(),
        // It lands on one day; it stays in the feed for a few so the player can
        // see what happened to the fuel line.
        until_day: world.time.day() + params.fuel_notice_days.max(1),
    }
}

/// Extra traffic on a pair somebody already flies.
fn demand_surge(world: &mut World, content: &Content) -> Option<Incident> {
    let params = &content.economy.incidents;
    let mut pairs: Vec<(AirportId, AirportId)> = Vec::new();
    for (_, route) in world.routes.iter() {
        if route.active {
            pairs.push(ordered(route.origin, route.destination));
        }
    }
    for airline in &world.competitors {
        if airline.bankrupt {
            continue;
        }
        for route in &airline.routes {
            let key = ordered(route.origin, route.destination);
            if !pairs.contains(&key) {
                pairs.push(key);
            }
        }
    }
    if pairs.is_empty() {
        return None;
    }
    let pick = world
        .rngs
        .gen_range_f32(Stream::Events, 0.0, pairs.len() as f32) as usize;
    let pair = pairs[pick % pairs.len()];
    let severity = world.rngs.gen_range_f32(
        Stream::Events,
        params.demand_severity_min,
        params.demand_severity_max,
    );
    let days = world.rngs.gen_range_f32(
        Stream::Events,
        params.demand_days_min as f32,
        params.demand_days_max as f32,
    ) as u32;
    Some(Incident {
        kind: IncidentKind::DemandSurge,
        airport: None,
        pair: Some(pair),
        severity,
        started_day: world.time.day(),
        until_day: world.time.day() + days.max(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::{new_campaign, Sim};
    use crate::time::Date;

    fn campaign(seed: u64) -> Sim {
        new_campaign(
            "Event Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            seed,
            Content::embedded().unwrap(),
        )
        .unwrap()
    }

    fn disrupt(sim: &mut Sim, airport: &str, severity: f32, days: u32) {
        let day = sim.world().time.day();
        sim.world_mut().incidents.push(Incident {
            kind: IncidentKind::AirportDisrupted,
            airport: Some(AirportId::new(airport)),
            pair: None,
            severity,
            started_day: day,
            until_day: day + days,
        });
    }

    #[test]
    fn a_closed_airport_has_no_room_for_anybody() {
        let mut sim = campaign(4);
        let eddh = AirportId::new("EDDH");
        let before = crate::slots::free(sim.world(), sim.content(), eddh);
        assert!(before > 0);
        disrupt(&mut sim, "EDDH", 1.0, 3);
        assert_eq!(capacity_factor(sim.world(), eddh), 0.0);
        assert_eq!(
            crate::slots::free(sim.world(), sim.content(), eddh),
            0,
            "an airport that is shut has nothing on offer"
        );
    }

    #[test]
    fn two_half_closures_leave_a_quarter() {
        let mut sim = campaign(4);
        disrupt(&mut sim, "EDDF", 0.5, 3);
        disrupt(&mut sim, "EDDF", 0.5, 3);
        assert!((capacity_factor(sim.world(), AirportId::new("EDDF")) - 0.25).abs() < 1e-6);
    }

    /// The visible half of a disruption: the aircraft stay on the ground.
    #[test]
    fn a_disrupted_airport_costs_the_player_flights() {
        let mut quiet = campaign(9);
        let mut hit = campaign(9);
        for sim in [&mut quiet, &mut hit] {
            sim.apply(Command::OpenRoute {
                origin: "EDDF".into(),
                destination: "EDDH".into(),
                price: 120.0,
                daily_frequency: 3,
            });
            let snapshot = sim.snapshot();
            sim.apply(Command::AssignAircraft {
                aircraft_id: snapshot.aircraft[0].id.clone(),
                route_id: snapshot.routes[0].id.clone(),
            });
        }
        disrupt(&mut hit, "EDDH", 1.0, 2);
        quiet.apply(Command::SkipDay);
        hit.apply(Command::SkipDay);

        let flown = |sim: &Sim| sim.world().history.last().unwrap().flights_completed;
        assert!(flown(&quiet) > 0, "the undisturbed airline has to fly");
        assert_eq!(flown(&hit), 0, "a shut airport grounds the route");
    }

    #[test]
    fn a_surge_puts_more_people_on_the_pair() {
        let mut sim = campaign(11);
        let pair = (AirportId::new("EDDF"), AirportId::new("EDDH"));
        assert_eq!(demand_factor(sim.world(), pair.0, pair.1), 1.0);
        let day = sim.world().time.day();
        sim.world_mut().incidents.push(Incident {
            kind: IncidentKind::DemandSurge,
            airport: None,
            pair: Some(ordered(pair.0, pair.1)),
            severity: 0.5,
            started_day: day,
            until_day: day + 3,
        });
        assert!((demand_factor(sim.world(), pair.0, pair.1) - 1.5).abs() < 1e-9);
        assert!(
            (demand_factor(sim.world(), pair.1, pair.0) - 1.5).abs() < 1e-9,
            "a pair is a pair in both directions"
        );
        assert_eq!(
            demand_factor(sim.world(), pair.0, AirportId::new("LEMD")),
            1.0,
            "and nowhere else"
        );
    }

    #[test]
    fn incidents_end() {
        let mut sim = campaign(6);
        disrupt(&mut sim, "EDDH", 0.8, 2);
        assert_eq!(sim.world().incidents.len(), 1);
        for _ in 0..4 {
            sim.apply(Command::SkipDay);
        }
        assert!(
            !sim.world()
                .incidents
                .iter()
                .any(|incident| incident.airport == Some(AirportId::new("EDDH"))
                    && incident.until_day <= sim.world().time.day()),
            "nothing should outlive its own end date"
        );
    }

    #[test]
    fn a_fuel_shock_moves_the_price_and_stays_in_the_band() {
        let mut sim = campaign(2);
        let params = Content::embedded().unwrap().economy.fuel;
        let before = sim.world().fuel.spot;
        let content = Content::embedded().unwrap();
        let shock = super::fuel_shock(sim.world_mut(), &content);
        let after = sim.world().fuel.spot;
        assert_ne!(before, after, "a shock has to move the price");
        assert!(after >= params.mean_price * params.floor);
        assert!(after <= params.mean_price * params.ceiling);
        assert!(
            (shock.severity > 0.0) == (after > before),
            "the sign has to say which way it went"
        );
    }

    #[test]
    fn things_happen_over_a_campaign() {
        let mut sim = campaign(15);
        let mut seen = 0;
        for _ in 0..(2 * 365) {
            let before = sim.world().incidents.len();
            sim.apply(Command::SkipDay);
            if sim.world().incidents.len() > before {
                seen += 1;
            }
        }
        assert!(seen > 5, "two years should not pass quietly: {seen}");
    }

    #[test]
    fn the_same_seed_has_the_same_weather() {
        let mut a = campaign(33);
        let mut b = campaign(33);
        for _ in 0..200 {
            a.apply(Command::SkipDay);
            b.apply(Command::SkipDay);
        }
        let describe = |sim: &Sim| {
            sim.world()
                .incidents
                .iter()
                .map(|i| format!("{:?}{:?}{}", i.kind, i.airport, i.until_day))
                .collect::<Vec<_>>()
        };
        assert_eq!(describe(&a), describe(&b));
        assert_eq!(a.world().fuel.spot, b.world().fuel.spot);
    }
}
