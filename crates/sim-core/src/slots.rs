//! Airport capacity.
//!
//! Until now an airport was an infinite hole. Any number of airlines could
//! pour any amount of frequency into it, so nothing on the map was scarce
//! except passengers, and a hub was worth no more than the demand around it.
//!
//! It is also what the payroll work ran into. A monopolist on a
//! capacity-scarce pair earns a rent that competition cannot touch, because a
//! rival entering only absorbs demand the player was never going to carry.
//! Capacity is the other side of that: when the airport itself is the
//! constraint, a rival taking slots is taking something the player wanted.
//!
//! A round trip consumes two movements at each end - one departure and one
//! arrival - and every airline draws on the same pool. Nothing is stored:
//! usage is counted from the active network each time it is asked for, the
//! same way the roster is.

use std::collections::BTreeMap;

use crate::ids::AirportId;
use crate::world::World;
use sim_content::Content;

/// Movements a route consumes at each of its two airports.
///
/// Two per round trip: the aircraft leaves and comes back. Counting only
/// departures would make a route look half as heavy at its destination as at
/// its origin, which is not how an apron works.
pub fn movements(daily_frequency: u32) -> u32 {
    daily_frequency * 2
}

/// Movements used at every airport, by everyone flying today.
pub fn usage(world: &World) -> BTreeMap<AirportId, u32> {
    let mut used: BTreeMap<AirportId, u32> = BTreeMap::new();
    let mut add = |airport: AirportId, count: u32| {
        *used.entry(airport).or_insert(0) += count;
    };

    for (_, route) in world.routes.iter() {
        if !route.active {
            continue;
        }
        let count = movements(route.daily_frequency);
        add(route.origin, count);
        add(route.destination, count);
    }
    for airline in &world.competitors {
        if airline.bankrupt {
            continue;
        }
        for route in &airline.routes {
            let count = movements(route.daily_frequency);
            add(route.origin, count);
            add(route.destination, count);
        }
    }
    used
}

/// Movements the player's own routes use at every airport.
pub fn player_usage(world: &World) -> BTreeMap<AirportId, u32> {
    let mut used: BTreeMap<AirportId, u32> = BTreeMap::new();
    for (_, route) in world.routes.iter() {
        if !route.active {
            continue;
        }
        let count = movements(route.daily_frequency);
        *used.entry(route.origin).or_insert(0) += count;
        *used.entry(route.destination).or_insert(0) += count;
    }
    used
}

/// Capacity at one airport. Zero for an airport that is not in the catalogue,
/// which keeps an unknown code from silently having unlimited room.
pub fn capacity(content: &Content, airport: AirportId) -> u32 {
    content
        .airport(airport.as_str())
        .map(|a| a.daily_slots)
        .unwrap_or(0)
}

/// Movements still free at one airport.
pub fn free(world: &World, content: &Content, airport: AirportId) -> u32 {
    let used = usage(world).get(&airport).copied().unwrap_or(0);
    capacity(content, airport).saturating_sub(used)
}

/// The airport that would run out first, if a route of `frequency` were added
/// between these two - and how much room it actually has.
///
/// `exclude` lets a route be repriced or retimed without competing with
/// itself: its current movements are taken out of the count before the new
/// ones are checked.
pub fn blocking_airport(
    world: &World,
    content: &Content,
    origin: AirportId,
    destination: AirportId,
    frequency: u32,
    exclude: Option<crate::ids::RouteId>,
) -> Option<(AirportId, u32, u32)> {
    let mut used = usage(world);
    if let Some(id) = exclude {
        if let Some(route) = world.routes.get(id) {
            if route.active {
                let count = movements(route.daily_frequency);
                for airport in [route.origin, route.destination] {
                    let entry = used.entry(airport).or_insert(0);
                    *entry = entry.saturating_sub(count);
                }
            }
        }
    }

    let needed = movements(frequency);
    for airport in [origin, destination] {
        let free = capacity(content, airport).saturating_sub(used.get(&airport).copied().unwrap_or(0));
        if needed > free {
            return Some((airport, needed, free));
        }
    }
    None
}

/// The highest frequency that fits at both ends.
///
/// Used by the rivals, which would otherwise plan a schedule the apron cannot
/// take and quietly have it refused.
pub fn frequency_that_fits(
    world: &World,
    content: &Content,
    origin: AirportId,
    destination: AirportId,
    wanted: u32,
) -> u32 {
    let used = usage(world);
    let room = [origin, destination]
        .iter()
        .map(|airport| {
            capacity(content, *airport).saturating_sub(used.get(airport).copied().unwrap_or(0))
        })
        .min()
        .unwrap_or(0);
    wanted.min(room / 2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::{new_campaign, Sim};
    use crate::time::Date;

    fn campaign() -> Sim {
        new_campaign(
            "Test Air",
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

    #[test]
    fn a_round_trip_costs_two_movements_at_each_end() {
        let mut sim = campaign();
        let before_origin = free(sim.world(), sim.content(), AirportId::new("EDDF"));
        let before_destination = free(sim.world(), sim.content(), AirportId::new("EDDH"));

        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 3,
        });

        assert_eq!(
            free(sim.world(), sim.content(), AirportId::new("EDDF")),
            before_origin - 6,
            "three round trips are six movements at the origin"
        );
        assert_eq!(
            free(sim.world(), sim.content(), AirportId::new("EDDH")),
            before_destination - 6,
            "and six at the destination - an aircraft lands there too"
        );
    }

    /// Fills EDDH from the rival side until exactly two movements are left -
    /// room for one round trip and no more. Computed from what is actually
    /// free rather than from capacity: other rivals are already there, and
    /// assuming otherwise is how the first version of these tests was wrong.
    fn leave_room_for_one_round_trip(sim: &mut Sim) {
        let room = free(sim.world(), sim.content(), AirportId::new("EDDH"));
        assert!(room >= 4, "the fixture needs some room to give away");
        let fill = room / 2 - 1;
        sim.world_mut().competitors[0]
            .routes
            .push(crate::world::AiRoute {
                origin: AirportId::new("EDDH"),
                destination: AirportId::new("EDDM"),
                distance_km: 600.0,
                price: crate::money::Money::from_units(150),
                type_id: "rj-70".into(),
                seats: 70,
                daily_frequency: fill,
                opened_day: 0,
                pax_today: 0,
                window_profit: crate::money::Money::ZERO,
                window_passengers: 0,
                window_seats: 0,
            });
        assert_eq!(
            free(sim.world(), sim.content(), AirportId::new("EDDH")),
            room - fill * 2
        );
    }

    /// The whole point: an airport is finite, and the refusal says which one
    /// and by how much rather than silently capping the schedule.
    #[test]
    fn a_route_into_a_full_airport_is_refused_with_a_reason() {
        let mut sim = campaign();
        leave_room_for_one_round_trip(&mut sim);

        let refused = sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 4,
        });
        let rejection = refused
            .iter()
            .find_map(|event| match event {
                crate::event::Event::CommandRejected { reason } => Some(reason.clone()),
                _ => None,
            })
            .expect("a refusal, not a silent no-op");
        assert!(
            matches!(&rejection, crate::command::Rejection::NoSlots { airport, .. } if airport == "EDDH"),
            "the refusal should name the airport that is full, got {rejection:?}"
        );

        // One round trip still fits.
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 1,
        });
        assert_eq!(sim.snapshot().routes.len(), 1);
    }

    /// A route must not compete with itself when its frequency is changed, or
    /// a schedule could never be set back to what it already is.
    #[test]
    fn raising_a_frequency_is_checked_against_the_new_movements_only() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 4,
        });
        let route_id = sim.snapshot().routes[0].id.clone();
        sim.apply(Command::SetRouteFrequency {
            route_id,
            daily_frequency: 4,
        });
        assert_eq!(sim.snapshot().routes[0].daily_frequency, 4);
    }

    #[test]
    fn a_frequency_that_does_not_fit_is_refused() {
        let mut sim = campaign();
        leave_room_for_one_round_trip(&mut sim);
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 1,
        });
        assert_eq!(sim.snapshot().routes.len(), 1, "the first round trip fits");

        let route_id = sim.snapshot().routes[0].id.clone();
        sim.apply(Command::SetRouteFrequency {
            route_id,
            daily_frequency: 2,
        });
        assert_eq!(
            sim.snapshot().routes[0].daily_frequency,
            1,
            "there is no room for a second round trip, so nothing should change"
        );
    }

    #[test]
    fn the_rivals_stay_inside_the_capacity_they_are_given() {
        let sim = campaign();
        for (airport, used) in usage(sim.world()) {
            let cap = capacity(sim.content(), airport);
            assert!(
                used <= cap,
                "{airport} is over capacity before a day has passed: {used} of {cap}"
            );
        }
    }

    #[test]
    fn an_airport_nobody_knows_has_no_room_rather_than_infinite_room() {
        let sim = campaign();
        assert_eq!(capacity(sim.content(), AirportId::new("ZZZZ")), 0);
    }
}
