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
//!
//! Every question here is asked *by somebody*. Room an airline has reserved
//! for itself is room it can still use; the same reservation is room nobody
//! else can touch. That is why the functions take a [`Holder`] rather than
//! quietly meaning "the player" - when only the player could hold gates, the
//! two readings were the same and the distinction could be left implicit.

use std::collections::BTreeMap;

use crate::ids::AirportId;
use crate::money::Money;
use crate::world::World;
use sim_content::Content;

/// Who is asking.
///
/// A rival is addressed by its index in `world.competitors`, which is stable
/// for the life of a campaign: airlines are never removed, only marked
/// bankrupt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Player,
    Rival(usize),
}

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
    // Work in hand takes room too. A charter is one round trip rather than a
    // daily one, so holding the movements for as long as the job is on the
    // books overstates it - in the safe direction: a full airport cannot take
    // on work it has nowhere to fly.
    for charter in world.charters.values() {
        if matches!(charter.state, crate::world::CharterState::Accepted { .. }) {
            add(charter.origin, 2);
            add(charter.destination, 2);
        }
    }
    used
}

/// Movements one airline's own routes use at every airport.
pub fn usage_of(world: &World, holder: Holder) -> BTreeMap<AirportId, u32> {
    let mut used: BTreeMap<AirportId, u32> = BTreeMap::new();
    let mut add = |airport: AirportId, count: u32| {
        *used.entry(airport).or_insert(0) += count;
    };
    match holder {
        Holder::Player => {
            for (_, route) in world.routes.iter() {
                if route.active {
                    let count = movements(route.daily_frequency);
                    add(route.origin, count);
                    add(route.destination, count);
                }
            }
            for charter in world.charters.values() {
                if matches!(charter.state, crate::world::CharterState::Accepted { .. }) {
                    add(charter.origin, 2);
                    add(charter.destination, 2);
                }
            }
        }
        Holder::Rival(index) => {
            if let Some(airline) = world.competitors.get(index) {
                if !airline.bankrupt {
                    for route in &airline.routes {
                        let count = movements(route.daily_frequency);
                        add(route.origin, count);
                        add(route.destination, count);
                    }
                }
            }
        }
    }
    used
}

/// Movements the player's own routes use at every airport.
pub fn player_usage(world: &World) -> BTreeMap<AirportId, u32> {
    usage_of(world, Holder::Player)
}

/// One airline's movements at a single airport.
pub fn used_at(world: &World, holder: Holder, airport: AirportId) -> u32 {
    let mut used = 0;
    let mut count = |origin: AirportId, destination: AirportId, frequency: u32| {
        if origin == airport || destination == airport {
            used += movements(frequency);
        }
    };
    match holder {
        Holder::Player => {
            for (_, route) in world.routes.iter() {
                if route.active {
                    count(route.origin, route.destination, route.daily_frequency);
                }
            }
            for charter in world.charters.values() {
                if matches!(charter.state, crate::world::CharterState::Accepted { .. })
                    && (charter.origin == airport || charter.destination == airport)
                {
                    used += 2;
                }
            }
        }
        Holder::Rival(index) => {
            if let Some(airline) = world.competitors.get(index) {
                if !airline.bankrupt {
                    for route in &airline.routes {
                        count(route.origin, route.destination, route.daily_frequency);
                    }
                }
            }
        }
    }
    used
}

/// The gates an airline holds at an airport.
pub fn gates_of(world: &World, holder: Holder, airport: AirportId) -> u32 {
    let gates = match holder {
        Holder::Player => &world.airline.gates,
        Holder::Rival(index) => match world.competitors.get(index) {
            Some(airline) if !airline.bankrupt => &airline.gates,
            _ => return 0,
        },
    };
    gates.get(&airport).copied().unwrap_or(0)
}

/// Movements an airline has reserved at an airport by holding gates.
pub fn reserved(world: &World, content: &Content, holder: Holder, airport: AirportId) -> u32 {
    gates_of(world, holder, airport).saturating_mul(content.economy.gates.movements_per_gate)
}

/// The part of an airline's reservation that is not yet flown - the only part
/// that takes anything away from anybody else.
fn unused_reservation(world: &World, content: &Content, holder: Holder, airport: AirportId) -> u32 {
    let reserved = reserved(world, content, holder, airport);
    if reserved == 0 {
        // The common case by far, and worth the early exit: it saves walking
        // an airline's whole network to find out it reserved nothing.
        return 0;
    }
    reserved.saturating_sub(used_at(world, holder, airport))
}

/// Everyone else's standing reservations, which are not on offer to `holder`.
///
/// Public because a player looking at an airport that offers nothing deserves
/// to see why: room a rival has reserved is a different answer from room a
/// rival is already flying.
pub fn reserved_by_others(
    world: &World,
    content: &Content,
    holder: Holder,
    airport: AirportId,
) -> u32 {
    let mut blocked = 0;
    if holder != Holder::Player {
        blocked += unused_reservation(world, content, Holder::Player, airport);
    }
    for index in 0..world.competitors.len() {
        if holder != Holder::Rival(index) {
            blocked += unused_reservation(world, content, Holder::Rival(index), airport);
        }
    }
    blocked
}

/// Capacity at one airport on a normal day. Zero for an airport that is not in
/// the catalogue, which keeps an unknown code from silently having unlimited
/// room.
pub fn capacity(content: &Content, airport: AirportId) -> u32 {
    content
        .airport(airport.as_str())
        .map(|a| a.daily_slots)
        .unwrap_or(0)
}

/// Capacity at one airport *today*, after whatever the world is doing to it.
///
/// Everything that asks how much room there is goes through here rather than
/// through `capacity`, so a closure is felt by the player, the rivals and the
/// gate market alike - there is one apron, and it is the same size for
/// everybody.
pub fn capacity_today(world: &World, content: &Content, airport: AirportId) -> u32 {
    let full = capacity(content, airport);
    (full as f32 * crate::incidents::capacity_factor(world, airport)).floor() as u32
}

/// Movements still free at one airport, as seen by one airline.
///
/// Everything everyone is flying is gone, and so is every reservation but this
/// airline's own. A gate creates no capacity - nobody builds a runway by
/// leasing a stand - it keeps capacity the airport already has from being
/// taken first, which is exactly what a slot holding does.
pub fn free_for(world: &World, content: &Content, holder: Holder, airport: AirportId) -> u32 {
    let used = usage(world).get(&airport).copied().unwrap_or(0);
    capacity_today(world, content, airport)
        .saturating_sub(used)
        .saturating_sub(reserved_by_others(world, content, holder, airport))
}

/// Movements still free at one airport, for the player.
pub fn free(world: &World, content: &Content, airport: AirportId) -> u32 {
    free_for(world, content, Holder::Player, airport)
}

/// Gates this airline could still take on at an airport.
///
/// A holding covers everything the airline has at the airport, the movements
/// it is already flying included - a reservation is a total, not an increment,
/// so room it occupies is room it may also hold. What it cannot have is what
/// somebody else is flying or holding.
///
/// Getting this wrong made the mechanic unusable for exactly the airlines it
/// was meant for: an incumbent that already filled half its hub was told it
/// could not reserve that half, so it could never buy the headroom on top of
/// it, and the only airlines able to protect a hub were the ones that had not
/// built one yet.
pub fn leasable_gates(world: &World, content: &Content, holder: Holder, airport: AirportId) -> u32 {
    let per_gate = content.economy.gates.movements_per_gate.max(1);
    // Everyone else takes up whichever is larger, what they fly or what they
    // hold.
    let mut taken = 0u32;
    let mut claim = |other: Holder| {
        if other != holder {
            taken = taken.saturating_add(
                used_at(world, other, airport).max(reserved(world, content, other, airport)),
            );
        }
    };
    claim(Holder::Player);
    for index in 0..world.competitors.len() {
        claim(Holder::Rival(index));
    }
    let ceiling = capacity_today(world, content, airport).saturating_sub(taken) / per_gate;
    ceiling.saturating_sub(gates_of(world, holder, airport))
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
    let excluded = |airport: AirportId| -> u32 {
        let Some(id) = exclude else { return 0 };
        let Some(route) = world.routes.get(id) else {
            return 0;
        };
        if route.active && (route.origin == airport || route.destination == airport) {
            movements(route.daily_frequency)
        } else {
            0
        }
    };

    let needed = movements(frequency);
    for airport in [origin, destination] {
        // The player's own gates count in its favour here, which is the whole
        // point of holding them: the room they reserve is room the player can
        // still open a route into.
        let free = free_for(world, content, Holder::Player, airport) + excluded(airport);
        if needed > free {
            return Some((airport, needed, free));
        }
    }
    None
}

/// The highest frequency that fits at both ends, for this airline.
///
/// Used by the rivals, which would otherwise plan a schedule the apron cannot
/// take and quietly have it refused.
pub fn frequency_that_fits(
    world: &World,
    content: &Content,
    holder: Holder,
    origin: AirportId,
    destination: AirportId,
    wanted: u32,
) -> u32 {
    let room = [origin, destination]
        .iter()
        .map(|airport| free_for(world, content, holder, *airport))
        .min()
        .unwrap_or(0);
    wanted.min(room / 2)
}

/// What one set of gate holdings costs for a day. Shared by the player and the
/// rivals so the two cannot drift.
pub fn gate_cost_of(gates: &BTreeMap<AirportId, u32>, content: &Content) -> Money {
    let params = &content.economy.gates;
    let mut total = 0.0;
    for (airport, count) in gates {
        if let Some(def) = content.airport(airport.as_str()) {
            total += params.daily_lease(def.catchment) * *count as f64;
        }
    }
    Money::from_f64(total)
}

/// What holding the player's current gates costs for a day.
pub fn daily_gate_cost(world: &World, content: &Content) -> Money {
    gate_cost_of(&world.airline.gates, content)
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
        let rivals_before = free_for(sim.world(), sim.content(), Holder::Rival(0), eddf);

        sim.apply(Command::LeaseGates {
            airport: "EDDF".into(),
            count: 3,
        });
        assert_eq!(sim.world().airline.gates.get(&eddf), Some(&3));

        let per_gate = sim.content().economy.gates.movements_per_gate;
        assert_eq!(
            reserved(sim.world(), sim.content(), Holder::Player, eddf),
            3 * per_gate
        );
        assert_eq!(
            free_for(sim.world(), sim.content(), Holder::Rival(0), eddf),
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
        assert_eq!(
            leasable_gates(sim.world(), sim.content(), Holder::Player, eddh),
            0
        );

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
        let rivals_with_gates = free_for(sim.world(), sim.content(), Holder::Rival(0), eddf);

        // Fly into exactly the room the gates reserve.
        let per_gate = sim.content().economy.gates.movements_per_gate;
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: per_gate,
        });
        assert_eq!(
            free_for(sim.world(), sim.content(), Holder::Rival(0), eddf),
            rivals_with_gates,
            "using reserved room must not take a second bite out of the rivals"
        );
    }

    /// The mirror of the test above, and the reason this module now asks who
    /// wants to know: what a rival reserves is gone for the player too.
    #[test]
    fn a_rivals_gate_takes_room_away_from_the_player() {
        let mut sim = campaign();
        let eddh = AirportId::new("EDDH");
        let before = free(sim.world(), sim.content(), eddh);
        let per_gate = sim.content().economy.gates.movements_per_gate;

        // Two gates at Hamburg for an airline that flies nothing there, so the
        // whole reservation is headroom rather than room it already occupies.
        let rival = Holder::Rival(0);
        assert_eq!(used_at(sim.world(), rival, eddh), 0, "fixture assumption");
        sim.world_mut().competitors[0].gates.insert(eddh, 2);

        assert_eq!(
            free(sim.world(), sim.content(), eddh),
            before - 2 * per_gate,
            "the player should lose exactly what the rival reserved"
        );
        assert_eq!(
            free_for(sim.world(), sim.content(), rival, eddh),
            before,
            "and the rival should keep the room it paid for"
        );
    }

    /// The same rule that stops the player reserving twice, applied to a rival.
    #[test]
    fn a_rivals_reservation_it_is_already_flying_blocks_nobody() {
        let mut sim = campaign();
        let eddh = AirportId::new("EDDH");
        let per_gate = sim.content().economy.gates.movements_per_gate;

        sim.world_mut().competitors[0]
            .routes
            .push(crate::world::AiRoute {
                origin: eddh,
                destination: AirportId::new("LEMD"),
                distance_km: 2000.0,
                price: crate::money::Money::from_units(200),
                type_id: "rj-70".into(),
                seats: 70,
                daily_frequency: per_gate / 2,
                opened_day: 0,
                pax_today: 0,
                window_profit: crate::money::Money::ZERO,
                window_passengers: 0,
                window_seats: 0,
            });
        let with_route = free(sim.world(), sim.content(), eddh);

        // One gate covers exactly the movements it just started flying.
        sim.world_mut().competitors[0].gates.insert(eddh, 1);
        assert_eq!(
            free(sim.world(), sim.content(), eddh),
            with_route,
            "a reservation the holder is flying must not be charged to everyone twice"
        );
    }

    /// A holding covers what the airline already flies, or an incumbent could
    /// never buy headroom on top of its own position.
    #[test]
    fn the_room_an_airline_flies_is_room_it_may_also_hold() {
        let mut sim = campaign();
        let eddf = AirportId::new("EDDF");
        let per_gate = sim.content().economy.gates.movements_per_gate;
        let before = leasable_gates(sim.world(), sim.content(), Holder::Player, eddf);

        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: per_gate,
        });
        assert_eq!(sim.snapshot().routes.len(), 1, "the route has to open");
        assert_eq!(
            leasable_gates(sim.world(), sim.content(), Holder::Player, eddf),
            before,
            "flying into an airport must not reduce what the airline may reserve there"
        );
    }

    #[test]
    fn an_airline_cannot_hold_what_another_is_flying() {
        let mut sim = campaign();
        leave_room_for_one_round_trip(&mut sim);
        let eddh = AirportId::new("EDDH");
        assert_eq!(
            leasable_gates(sim.world(), sim.content(), Holder::Rival(1), eddh),
            0,
            "airline 0 filled the airport, so airline 1 has nothing to take"
        );
    }

    #[test]
    fn an_airport_nobody_knows_has_no_room_rather_than_infinite_room() {
        let sim = campaign();
        assert_eq!(capacity(sim.content(), AirportId::new("ZZZZ")), 0);
    }
}
