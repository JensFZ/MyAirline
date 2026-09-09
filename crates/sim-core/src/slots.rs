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

/// Movements the rivals are using at every airport.
pub fn rival_usage(world: &World) -> BTreeMap<AirportId, u32> {
    let mut used: BTreeMap<AirportId, u32> = BTreeMap::new();
    for airline in &world.competitors {
        if airline.bankrupt {
            continue;
        }
        for route in &airline.routes {
            let count = movements(route.daily_frequency);
            *used.entry(route.origin).or_insert(0) += count;
            *used.entry(route.destination).or_insert(0) += count;
        }
    }
    used
}

/// Movements the player has reserved at an airport by holding gates.
pub fn leased(world: &World, content: &Content, airport: AirportId) -> u32 {
    world
        .airline
        .gates
        .get(&airport)
        .copied()
        .unwrap_or(0)
        .saturating_mul(content.economy.gates.movements_per_gate)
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

/// Movements still free at one airport, for the player.
///
/// The player competes for everything the rivals have not taken - including
/// the movements it has reserved for itself, which is the point of reserving
/// them.
pub fn free(world: &World, content: &Content, airport: AirportId) -> u32 {
    let used = usage(world).get(&airport).copied().unwrap_or(0);
    capacity(content, airport).saturating_sub(used)
}

/// Movements still free at one airport, for a rival.
///
/// Anything the player holds a gate for is not on offer. A gate creates no
/// capacity - nobody builds a runway by leasing a stand - it keeps capacity
/// the airport already has from being taken first, which is exactly what a
/// slot holding does.
pub fn free_for_rivals(world: &World, content: &Content, airport: AirportId) -> u32 {
    let used = rival_usage(world).get(&airport).copied().unwrap_or(0);
    let mine = player_usage(world).get(&airport).copied().unwrap_or(0);
    // The player's own movements count against the airport too; its gates only
    // protect what it has not already spent.
    let reserved = leased(world, content, airport).saturating_sub(mine);
    capacity(content, airport)
        .saturating_sub(used)
        .saturating_sub(mine)
        .saturating_sub(reserved)
}

/// Gates the player could still take on at an airport.
///
/// Only out of what is genuinely spare: a gate cannot be leased out from under
/// an airline that is already flying, so at a full airport the answer is none.
/// That is the honest limit of this lever - it rewards securing room before it
/// runs out, and does nothing once it has.
pub fn leasable_gates(world: &World, content: &Content, airport: AirportId) -> u32 {
    let per_gate = content.economy.gates.movements_per_gate.max(1);
    let rivals = rival_usage(world).get(&airport).copied().unwrap_or(0);
    let mine = player_usage(world).get(&airport).copied().unwrap_or(0);
    let held = leased(world, content, airport);
    let spare = capacity(content, airport)
        .saturating_sub(rivals)
        .saturating_sub(mine.max(held));
    spare / per_gate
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
    let room = [origin, destination]
        .iter()
        .map(|airport| free_for_rivals(world, content, *airport))
        .min()
        .unwrap_or(0);
    wanted.min(room / 2)
}

/// What holding the current gates costs for a day.
pub fn daily_gate_cost(world: &World, content: &Content) -> crate::money::Money {
    let params = &content.economy.gates;
    let mut total = 0.0;
    for (airport, count) in &world.airline.gates {
        if let Some(def) = content.airport(airport.as_str()) {
            total += params.daily_lease(def.catchment) * *count as f64;
        }
    }
    crate::money::Money::from_f64(total)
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

    /// The promise a gate makes. It creates nothing; it keeps room the airport
    /// already has out of a rival's reach.
    #[test]
    fn a_gate_takes_room_away_from_the_rivals_without_creating_any() {
        let mut sim = campaign();
        let eddf = AirportId::new("EDDF");
        let total = capacity(sim.content(), eddf);
        let rivals_before = free_for_rivals(sim.world(), sim.content(), eddf);

        sim.apply(Command::LeaseGates {
            airport: "EDDF".into(),
            count: 3,
        });
        assert_eq!(sim.world().airline.gates.get(&eddf), Some(&3));

        let per_gate = sim.content().economy.gates.movements_per_gate;
        assert_eq!(leased(sim.world(), sim.content(), eddf), 3 * per_gate);
        assert_eq!(
            free_for_rivals(sim.world(), sim.content(), eddf),
            rivals_before - 3 * per_gate,
            "the rivals should lose exactly what was reserved"
        );
        assert_eq!(
            capacity(sim.content(), eddf),
            total,
            "a gate must not invent capacity"
        );
    }

    #[test]
    fn leasing_costs_money_up_front_and_every_day_after() {
        let mut sim = campaign();
        let before = sim.world().airline.cash;
        sim.apply(Command::LeaseGates {
            airport: "EDDF".into(),
            count: 2,
        });
        assert!(sim.world().airline.cash < before, "setup is not free");

        let daily = daily_gate_cost(sim.world(), sim.content());
        assert!(daily > crate::money::Money::ZERO);

        // And it is charged on a day with no routes at all.
        sim.apply(Command::SkipDay);
        let day = sim.world().history.last().expect("a closed day");
        assert!(
            day.gate_cost >= daily,
            "the lease is owed on a day nothing flew"
        );
    }

    #[test]
    fn a_released_gate_stops_costing_but_is_not_refunded() {
        let mut sim = campaign();
        sim.apply(Command::LeaseGates {
            airport: "EDDF".into(),
            count: 2,
        });
        let after_lease = sim.world().airline.cash;
        sim.apply(Command::ReleaseGates {
            airport: "EDDF".into(),
            count: 2,
        });
        assert_eq!(
            sim.world().airline.cash,
            after_lease,
            "giving a gate back is not a sale"
        );
        assert_eq!(sim.world().airline.gates.get(&AirportId::new("EDDF")), None);
        assert_eq!(
            daily_gate_cost(sim.world(), sim.content()),
            crate::money::Money::ZERO
        );
    }

    #[test]
    fn gates_cannot_be_taken_from_an_airline_already_flying() {
        let mut sim = campaign();
        leave_room_for_one_round_trip(&mut sim);
        let eddh = AirportId::new("EDDH");
        // Two movements free is not a gate's worth.
        assert_eq!(leasable_gates(sim.world(), sim.content(), eddh), 0);

        let refused = sim.apply(Command::LeaseGates {
            airport: "EDDH".into(),
            count: 1,
        });
        assert!(
            refused.iter().any(|event| matches!(
                event,
                crate::event::Event::CommandRejected {
                    reason: crate::command::Rejection::NoGatesAvailable { .. }
                }
            )),
            "leasing at a full airport should be refused, not silently ignored"
        );
        assert!(sim.world().airline.gates.is_empty());
    }

    #[test]
    fn releasing_more_gates_than_are_held_changes_nothing() {
        let mut sim = campaign();
        sim.apply(Command::LeaseGates {
            airport: "EDDF".into(),
            count: 1,
        });
        sim.apply(Command::ReleaseGates {
            airport: "EDDF".into(),
            count: 5,
        });
        assert_eq!(
            sim.world().airline.gates.get(&AirportId::new("EDDF")),
            Some(&1)
        );
    }

    /// A gate protects room the airline has not already spent. Once it is
    /// flying, its own movements are the reservation.
    #[test]
    fn a_gate_does_not_reserve_room_twice() {
        let mut sim = campaign();
        let eddf = AirportId::new("EDDF");
        sim.apply(Command::LeaseGates {
            airport: "EDDF".into(),
            count: 2,
        });
        let rivals_with_gates = free_for_rivals(sim.world(), sim.content(), eddf);

        // Fly into exactly the room the gates reserve.
        let per_gate = sim.content().economy.gates.movements_per_gate;
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: per_gate,
        });
        assert_eq!(
            free_for_rivals(sim.world(), sim.content(), eddf),
            rivals_with_gates,
            "using reserved room must not take a second bite out of the rivals"
        );
    }

    #[test]
    fn an_airport_nobody_knows_has_no_room_rather_than_infinite_room() {
        let sim = campaign();
        assert_eq!(capacity(sim.content(), AirportId::new("ZZZZ")), 0);
    }
}
