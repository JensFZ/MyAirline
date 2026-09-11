//! The airline's own maintenance base.
//!
//! Maintenance has always been available everywhere: an aircraft anywhere in
//! the world could be sent to the shop and came back as new. That is not
//! wrong - somebody will always sell a shop visit - but it was bought at
//! arm's length, at the going rate, and it never mattered where the fleet
//! actually stood.
//!
//! A hangar is that same work done in-house. It buys no new ability, only a
//! better price and a shorter visit, and only for aircraft standing at the
//! airport it was built at. What makes it a decision rather than an obvious
//! purchase is that the building is owed for every day, whether anything was
//! wheeled into it or not - the third such line after wages and gate leases -
//! and that bays are finite: an airport has only so much room to build on, and
//! a bay with an aircraft in it is not available for the next one.

use crate::ids::{AircraftId, AirportId};
use crate::money::Money;
use crate::world::{AircraftStatus, World};
use sim_content::Content;

/// Bays the airline has built at an airport.
pub fn bays(world: &World, airport: AirportId) -> u32 {
    world.airline.hangars.get(&airport).copied().unwrap_or(0)
}

/// The most bays this airport will ever allow. Zero for an airport that is not
/// in the catalogue, so an unknown code cannot be built on.
pub fn max_bays(content: &Content, airport: AirportId) -> u32 {
    content
        .airport(airport.as_str())
        .map(|a| content.economy.hangars.max_bays(a.catchment))
        .unwrap_or(0)
}

/// Bays that could still be built here.
pub fn buildable(world: &World, content: &Content, airport: AirportId) -> u32 {
    max_bays(content, airport).saturating_sub(bays(world, airport))
}

/// Bays with an aircraft in them right now.
pub fn occupied(world: &World, airport: AirportId) -> u32 {
    world
        .aircraft
        .iter()
        .filter(|(_, aircraft)| {
            aircraft.location == airport
                && matches!(
                    aircraft.status,
                    AircraftStatus::Maintenance { in_house: true, .. }
                )
        })
        .count() as u32
}

/// Bays free to take an aircraft now.
pub fn free_bays(world: &World, airport: AirportId) -> u32 {
    bays(world, airport).saturating_sub(occupied(world, airport))
}

/// What holding the built bays costs for a day.
pub fn daily_upkeep(world: &World, content: &Content) -> Money {
    let params = &content.economy.hangars;
    let mut total = 0.0;
    for (airport, count) in &world.airline.hangars {
        if let Some(def) = content.airport(airport.as_str()) {
            total += params.daily_upkeep(def.catchment) * *count as f64;
        }
    }
    Money::from_f64(total)
}

/// A shop visit, priced and timed for where this aircraft actually stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visit {
    /// Whether one of the airline's own bays is doing the work - and therefore
    /// whether a bay is taken for the duration.
    pub in_house: bool,
    pub cost: Money,
    pub minutes: u32,
}

/// Prices the visit this aircraft would get if it were sent to the shop now.
///
/// In-house whenever the aircraft is standing at an airport where the airline
/// has a bay free. Everything else is bought in at the full rate, which is
/// exactly what the game did before hangars existed.
pub fn visit(world: &World, content: &Content, id: AircraftId) -> Visit {
    let aircraft = &world.aircraft[id];
    let list_price = content
        .aircraft_type(&aircraft.type_id)
        .map(|t| t.price)
        .unwrap_or(0.0);
    let cost = sim_ops::maintenance_cost(list_price, aircraft.condition);
    let minutes = sim_ops::maintenance_minutes(aircraft.condition);

    let params = &content.economy.hangars;
    if free_bays(world, aircraft.location) > 0 {
        Visit {
            in_house: true,
            cost: Money::from_f64(cost * params.in_house_cost_share),
            minutes: ((minutes as f32) * params.in_house_time_share).ceil() as u32,
        }
    } else {
        Visit {
            in_house: false,
            cost: Money::from_f64(cost),
            minutes,
        }
    }
}

/// Aircraft a base would take in of its own accord: idle, worn past the
/// threshold, and standing where there is a bay free for them.
///
/// This is the part of a hangar the player feels without clicking anything.
/// Without it a base is a discount on a chore; with it, it is the reason the
/// chore stops needing attention at the airports the airline has invested in.
pub fn due(world: &World, content: &Content) -> Vec<AircraftId> {
    let threshold = content.economy.hangars.auto_maintenance_below;
    let mut free: std::collections::BTreeMap<AirportId, u32> = world
        .airline
        .hangars
        .keys()
        .map(|airport| (*airport, free_bays(world, *airport)))
        .collect();

    let mut due = Vec::new();
    for (id, aircraft) in world.aircraft.iter() {
        if !matches!(aircraft.status, AircraftStatus::Idle) || aircraft.condition >= threshold {
            continue;
        }
        // Work booked comes first. An aircraft on a charter is idle between
        // the acceptance and the departure, and taking it into the shop then
        // would miss the job and owe the penalty. The player can still send it
        // by hand; a base does not overrule a booking on its own.
        if aircraft.charter.is_some() {
            continue;
        }
        let Some(slot) = free.get_mut(&aircraft.location) else {
            continue;
        };
        if *slot == 0 {
            continue;
        }
        *slot -= 1;
        due.push(id);
    }
    due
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

    fn wear(sim: &mut Sim, id: AircraftId, condition: f32) {
        sim.world_mut().aircraft[id].condition = condition;
    }

    fn park(sim: &mut Sim, id: AircraftId, airport: &str) {
        sim.world_mut().aircraft[id].location = AirportId::new(airport);
        sim.world_mut().aircraft[id].status = AircraftStatus::Idle;
    }

    /// The starter fleet is one aircraft, so any test about a second one has
    /// to buy it - and check that it was actually bought rather than refused
    /// for want of cash.
    fn two_aircraft(sim: &mut Sim) -> Vec<AircraftId> {
        let before = sim.world().aircraft.len();
        sim.apply(Command::BuyAircraft {
            type_id: "rj-70".into(),
        });
        assert_eq!(
            sim.world().aircraft.len(),
            before + 1,
            "the second aircraft was not bought"
        );
        sim.world().aircraft.keys().collect()
    }

    fn first_aircraft(sim: &Sim) -> AircraftId {
        sim.world().aircraft.keys().next().unwrap()
    }

    /// The refusal a command produced, if any. A command that is quietly
    /// ignored would pass most of these tests otherwise.
    fn refusal(events: Vec<crate::event::Event>) -> Option<crate::command::Rejection> {
        events.iter().find_map(|event| match event {
            crate::event::Event::CommandRejected { reason } => Some(reason.clone()),
            _ => None,
        })
    }

    #[test]
    fn a_big_airport_allows_more_bays_than_a_small_one() {
        let content = Content::embedded().unwrap();
        let big = max_bays(&content, AirportId::new("EDDF"));
        let small = max_bays(&content, AirportId::new("EDDH"));
        assert!(big > small, "{big} at EDDF, {small} at EDDH");
        assert!(small >= 1, "even a small airport has room for one bay");
        assert_eq!(max_bays(&content, AirportId::new("ZZZZ")), 0);
    }

    #[test]
    fn without_a_bay_a_visit_is_bought_in_at_the_full_rate() {
        let mut sim = campaign();
        let id = first_aircraft(&sim);
        wear(&mut sim, id, 50.0);
        let quoted = visit(sim.world(), sim.content(), id);
        assert!(!quoted.in_house);
        assert_eq!(quoted.minutes, sim_ops::maintenance_minutes(50.0));
    }

    #[test]
    fn a_bay_makes_the_same_visit_cheaper_and_quicker() {
        let mut sim = campaign();
        let id = first_aircraft(&sim);
        wear(&mut sim, id, 50.0);
        park(&mut sim, id, "EDDF");
        let bought_in = visit(sim.world(), sim.content(), id);

        assert_eq!(
            refusal(sim.apply(Command::BuildHangar {
                airport: "EDDF".into(),
                bays: 1
            })),
            None
        );
        let in_house = visit(sim.world(), sim.content(), id);
        assert!(in_house.in_house);
        assert!(in_house.cost < bought_in.cost);
        assert!(in_house.minutes < bought_in.minutes);
    }

    #[test]
    fn a_bay_in_use_is_not_available_to_the_next_aircraft() {
        let mut sim = campaign();
        sim.apply(Command::BuildHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        let ids = two_aircraft(&mut sim);
        for id in &ids {
            wear(&mut sim, *id, 60.0);
            park(&mut sim, *id, "EDDF");
        }

        sim.apply(Command::SendToMaintenance {
            aircraft_id: crate::bridge_id::encode(ids[0]),
        });
        assert_eq!(free_bays(sim.world(), AirportId::new("EDDF")), 0);
        assert!(
            !visit(sim.world(), sim.content(), ids[1]).in_house,
            "the second aircraft has to buy its visit in"
        );
    }

    #[test]
    fn upkeep_is_owed_for_every_bay() {
        let mut sim = campaign();
        assert_eq!(daily_upkeep(sim.world(), sim.content()), Money::ZERO);
        sim.apply(Command::BuildHangar {
            airport: "EDDF".into(),
            bays: 2,
        });
        let two = daily_upkeep(sim.world(), sim.content());
        assert!(two > Money::ZERO);
        sim.apply(Command::CloseHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        let one = daily_upkeep(sim.world(), sim.content());
        assert_eq!(two, one + one, "two bays cost exactly twice one");
    }

    #[test]
    fn a_base_takes_in_a_worn_aircraft_standing_at_it() {
        let mut sim = campaign();
        sim.apply(Command::BuildHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        let ids = two_aircraft(&mut sim);
        park(&mut sim, ids[0], "EDDF");
        wear(&mut sim, ids[0], 20.0);
        park(&mut sim, ids[1], "EDDF");
        wear(&mut sim, ids[1], 90.0);

        let taken = due(sim.world(), sim.content());
        assert_eq!(taken, vec![ids[0]], "only the worn one, and only one bay");
    }

    /// A base must not take in an aircraft that has work booked. Worn but
    /// still flyable - 40 %, under the 45 % at which a base acts and over the
    /// 25 % at which the aircraft is grounded - is exactly the aircraft a
    /// player accepts a charter for, and wheeling it into the shop overnight
    /// would miss the job and owe the penalty for it.
    #[test]
    fn a_base_leaves_an_aircraft_with_a_charter_alone() {
        use crate::world::{Charter, CharterState};
        let mut sim = campaign();
        sim.apply(Command::BuildHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        let id = first_aircraft(&sim);
        park(&mut sim, id, "EDDF");
        wear(&mut sim, id, 40.0);
        assert_eq!(
            due(sim.world(), sim.content()),
            vec![id],
            "the fixture has to be an aircraft a base would otherwise take in"
        );

        let day = sim.world().time.day();
        let charter = sim.world_mut().charters.insert(Charter {
            origin: AirportId::new("EDDF"),
            destination: AirportId::new("EDDH"),
            distance_km: 412.0,
            passengers: 50,
            fee: Money::from_units(10_000),
            penalty: Money::from_units(5_000),
            posted_day: day,
            deadline_day: day + 5,
            state: CharterState::Accepted {
                aircraft: id,
                delivered: false,
            },
        });
        sim.world_mut().aircraft[id].charter = Some(charter);

        assert!(
            due(sim.world(), sim.content()).is_empty(),
            "an aircraft booked on a charter goes on the job, not into the shop"
        );
    }

    #[test]
    fn a_base_ignores_an_aircraft_standing_somewhere_else() {
        let mut sim = campaign();
        sim.apply(Command::BuildHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        let id = first_aircraft(&sim);
        park(&mut sim, id, "LEMD");
        wear(&mut sim, id, 20.0);
        assert!(due(sim.world(), sim.content()).is_empty());
    }

    #[test]
    fn an_airport_cannot_be_built_on_past_its_room() {
        let mut sim = campaign();
        let room = buildable(sim.world(), sim.content(), AirportId::new("EDDH"));
        assert!(room >= 1);
        let rejection = refusal(sim.apply(Command::BuildHangar {
            airport: "EDDH".into(),
            bays: room + 1,
        }));
        assert!(
            matches!(
                rejection,
                Some(crate::command::Rejection::NoHangarSpace { .. })
            ),
            "got {rejection:?}"
        );
    }

    #[test]
    fn a_bay_with_an_aircraft_in_it_cannot_be_closed() {
        let mut sim = campaign();
        sim.apply(Command::BuildHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        let id = first_aircraft(&sim);
        park(&mut sim, id, "EDDF");
        wear(&mut sim, id, 60.0);
        sim.apply(Command::SendToMaintenance {
            aircraft_id: crate::bridge_id::encode(id),
        });

        let rejection = refusal(sim.apply(Command::CloseHangar {
            airport: "EDDF".into(),
            bays: 1,
        }));
        assert!(
            matches!(
                rejection,
                Some(crate::command::Rejection::NotThatManyBays { held: 0, .. })
            ),
            "got {rejection:?}"
        );
    }

    #[test]
    fn building_costs_cash_and_closing_refunds_none_of_it() {
        let mut sim = campaign();
        let before = sim.world().airline.cash;
        sim.apply(Command::BuildHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        let after = sim.world().airline.cash;
        assert!(after < before, "a bay is paid for when it is built");
        sim.apply(Command::CloseHangar {
            airport: "EDDF".into(),
            bays: 1,
        });
        assert_eq!(
            sim.world().airline.cash,
            after,
            "closing a bay stops the upkeep and returns nothing"
        );
    }
}
