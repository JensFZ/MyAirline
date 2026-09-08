//! Who works here, what they cost, and what happens when there are too few.
//!
//! The rules themselves are pure functions in `sim_econ::staff`; this is where
//! they meet the world. Nothing about a roster is stored beyond four
//! headcounts - what is required, what it costs and what is short are all
//! derived from the fleet and the network every time they are asked for.
//!
//! Payroll exists because the cost model had no line that survives an idle
//! fleet. Fuel, block hours, airport charges and aircraft upkeep all stop when
//! the aircraft does, so an airline with a scarce trunk route collected a
//! scarcity rent against almost no fixed cost. Salaries are owed on a day
//! nothing flies, which is what turns a margin into a result that has to be
//! earned.

use std::collections::BTreeSet;

use crate::ids::AircraftId;
use crate::money::Money;
use crate::world::{Competitor, World};
use sim_content::Content;
use sim_econ::staff::{self, Requirement, Role};

/// Airports the airline touches: its base, plus both ends of every active
/// route. Ground staff are needed at all of them.
pub fn served_airports(world: &World) -> u32 {
    let mut codes = BTreeSet::new();
    codes.insert(world.airline.home_base);
    for (_, route) in world.routes.iter() {
        if route.active {
            codes.insert(route.origin);
            codes.insert(route.destination);
        }
    }
    codes.len() as u32
}

/// The roster the player's airline currently needs.
pub fn requirement(world: &World, content: &Content) -> Requirement {
    let seats: Vec<u32> = world
        .aircraft
        .iter()
        .map(|(_, aircraft)| aircraft.seats)
        .collect();
    staff::required(&seats, served_airports(world), &content.economy.staff)
}

/// One day of salaries.
pub fn daily_payroll(world: &World, content: &Content) -> Money {
    let staff = &world.airline.staff;
    Money::from_f64(staff::daily_payroll(
        staff.pilots,
        staff.cabin,
        staff.technicians,
        staff.ground,
        &content.economy.staff,
    ))
}

/// How short the airline is in each role. Zero where it is not short.
pub fn shortfall(world: &World, content: &Content) -> Requirement {
    let need = requirement(world, content);
    let have = &world.airline.staff;
    Requirement {
        pilots: need.pilots.saturating_sub(have.pilots),
        cabin: need.cabin.saturating_sub(have.cabin),
        technicians: need.technicians.saturating_sub(have.technicians),
        ground: need.ground.saturating_sub(have.ground),
    }
}

/// Decides which aircraft have a crew today.
///
/// Flight and cabin crew are a hard constraint, not a penalty: an aircraft
/// without a crew does not depart. The order is deliberate - aircraft that
/// have a route are crewed before aircraft that do not, and registration
/// breaks the tie - so a shortage grounds the machines that were earning
/// least, and does so identically in every run.
pub fn recrew(world: &mut World, content: &Content) {
    let params = &content.economy.staff;

    let mut order: Vec<(bool, String, AircraftId)> = world
        .aircraft
        .iter()
        .map(|(id, aircraft)| {
            (
                aircraft.route.is_none(),
                aircraft.registration.clone(),
                id,
            )
        })
        .collect();
    order.sort();

    let mut pilots = world.airline.staff.pilots as f64;
    let mut cabin = world.airline.staff.cabin as f64;

    for (_, _, id) in order {
        let seats = world.aircraft[id].seats;
        let (need_pilots, need_cabin, _) = staff::per_aircraft(seats, params);
        let crewed = pilots >= need_pilots && cabin >= need_cabin;
        if crewed {
            pilots -= need_pilots;
            cabin -= need_cabin;
        }
        world.aircraft[id].crewed = crewed;
    }
}

/// How many aircraft are grounded for want of a crew.
pub fn uncrewed(world: &World) -> u32 {
    world
        .aircraft
        .iter()
        .filter(|(_, aircraft)| !aircraft.crewed)
        .count() as u32
}

/// How much of an aircraft's wear the technicians on hand prevent.
pub fn condition_relief(world: &World, content: &Content) -> f32 {
    staff::condition_relief(
        world.airline.staff.technicians,
        requirement(world, content).technicians,
        &content.economy.staff,
    )
}

/// Reputation given up for being short of ground staff, in points.
///
/// Ground handling is what a passenger actually experiences: queues, bags,
/// boarding. Being short of it does not stop an aircraft, it makes the airline
/// worse to fly with, so it belongs on reputation and not on dispatch.
pub fn ground_reputation_penalty(world: &World, content: &Content) -> f32 {
    let need = requirement(world, content).ground;
    if need == 0 {
        return 0.0;
    }
    let have = world.airline.staff.ground.min(need);
    let short = 1.0 - have as f32 / need as f32;
    short * content.economy.staff.understaffed_reputation_penalty
}

/// The roster to open a campaign with: exactly what the starter fleet and the
/// home base need, so the player begins correctly staffed rather than having
/// to discover the system before flying anything.
pub fn hire_to_requirement(world: &mut World, content: &Content) {
    let need = requirement(world, content);
    world.airline.staff.pilots = need.pilots;
    world.airline.staff.cabin = need.cabin;
    world.airline.staff.technicians = need.technicians;
    world.airline.staff.ground = need.ground;
}

/// What a rival's payroll comes to.
///
/// Rivals settle at route level rather than per departure, but they have to
/// carry the same fixed cost as the player or the player is the only airline
/// in the market paying wages - which would not be a challenge, it would be a
/// handicap. Each of a rival's routes is flown by one aircraft, and it serves
/// both ends of every route it holds.
pub fn competitor_payroll(airline: &Competitor, content: &Content) -> Money {
    let params = &content.economy.staff;
    let seats: Vec<u32> = airline
        .routes
        .iter()
        .filter_map(|route| content.aircraft_type(&route.type_id).map(|t| t.seats))
        .collect();
    if seats.is_empty() {
        return Money::ZERO;
    }
    let mut airports = BTreeSet::new();
    airports.insert(airline.base);
    for route in &airline.routes {
        airports.insert(route.origin);
        airports.insert(route.destination);
    }
    let need = staff::required(&seats, airports.len() as u32, params);
    Money::from_f64(staff::daily_payroll(
        need.pilots,
        need.cabin,
        need.technicians,
        need.ground,
        params,
    ))
}

/// Cost of taking `count` people of `role` on.
pub fn recruitment_cost(role: Role, count: u32, content: &Content) -> Money {
    Money::from_f64(staff::recruitment_cost(role, count, &content.economy.staff))
}

/// Cost of letting `count` people of `role` go.
pub fn severance_cost(role: Role, count: u32, content: &Content) -> Money {
    Money::from_f64(staff::severance_cost(role, count, &content.economy.staff))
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
    fn a_campaign_opens_correctly_staffed_and_fully_crewed() {
        let sim = campaign();
        assert_eq!(
            shortfall(sim.world(), sim.content()),
            Requirement::default(),
            "the opening roster should cover the starter fleet"
        );
        assert_eq!(uncrewed(sim.world()), 0);
    }

    /// The whole reason payroll exists: a cost that does not stop when the
    /// aircraft does.
    #[test]
    fn wages_are_owed_on_a_day_nothing_flies() {
        let mut sim = campaign();
        // No routes, so nothing can depart all day.
        sim.apply(Command::SkipDay);
        let day = sim.world().history.last().expect("a closed day").clone();
        assert_eq!(day.flights_completed, 0, "nothing should have flown");
        assert!(
            day.staff_cost > Money::ZERO,
            "an idle airline still owes its people"
        );
        assert!(
            day.profit().is_negative(),
            "a day with no flights and a payroll is a loss"
        );
    }

    #[test]
    fn buying_an_aircraft_without_crew_leaves_it_on_the_ground() {
        let mut sim = campaign();
        // A campaign opens with 60 M and spends 28 M on its first aircraft, so
        // only another regional jet is affordable. Asserting the purchase went
        // through matters: a rejected command would otherwise make the rest of
        // this test pass for the wrong reason.
        let fleet_before = sim.world().aircraft.len();
        sim.apply(Command::BuyAircraft {
            type_id: "rj-70".into(),
        });
        assert_eq!(
            sim.world().aircraft.len(),
            fleet_before + 1,
            "the aircraft was not actually bought"
        );
        assert_eq!(
            uncrewed(sim.world()),
            1,
            "the new aircraft has nobody to fly it"
        );
        let short = shortfall(sim.world(), sim.content());
        assert!(short.pilots > 0 && short.cabin > 0);

        // Hire exactly what is missing and it can fly.
        sim.apply(Command::HireStaff {
            role: "Pilot".into(),
            count: short.pilots,
        });
        sim.apply(Command::HireStaff {
            role: "Cabin".into(),
            count: short.cabin,
        });
        assert_eq!(uncrewed(sim.world()), 0);
    }

    /// A shortage grounds the aircraft that were earning least, and does so the
    /// same way every run - otherwise a campaign would not replay.
    #[test]
    fn a_shortage_grounds_the_unassigned_aircraft_first() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 2,
        });
        let snap = sim.snapshot();
        sim.apply(Command::AssignAircraft {
            aircraft_id: snap.aircraft[0].id.clone(),
            route_id: snap.routes[0].id.clone(),
        });
        // A second aircraft, and only enough crew for one.
        sim.apply(Command::BuyAircraft {
            type_id: "rj-70".into(),
        });
        assert_eq!(uncrewed(sim.world()), 1);

        let flying_has_crew = sim
            .world()
            .aircraft
            .iter()
            .find(|(_, a)| a.route.is_some())
            .map(|(_, a)| a.crewed);
        assert_eq!(
            flying_has_crew,
            Some(true),
            "the aircraft with a route should keep its crew"
        );
    }

    #[test]
    fn hiring_and_firing_both_cost_money() {
        let mut sim = campaign();
        let before = sim.world().airline.cash;
        sim.apply(Command::HireStaff {
            role: "Ground".into(),
            count: 10,
        });
        let after_hire = sim.world().airline.cash;
        assert!(after_hire < before, "recruitment is not free");

        sim.apply(Command::FireStaff {
            role: "Ground".into(),
            count: 10,
        });
        assert!(
            sim.world().airline.cash < after_hire,
            "severance is not free either"
        );
        // And the headcount is back where it started.
        assert_eq!(
            sim.world().airline.staff.ground,
            requirement(sim.world(), sim.content()).ground
        );
    }

    #[test]
    fn a_role_that_does_not_exist_is_rejected_rather_than_ignored() {
        let mut sim = campaign();
        let staff = sim.world().airline.staff;
        sim.apply(Command::HireStaff {
            role: "Astronaut".into(),
            count: 3,
        });
        assert_eq!(
            sim.world().airline.staff.total(),
            staff.total(),
            "an unknown role must not quietly hire nobody and report success"
        );
    }

    #[test]
    fn nobody_can_be_let_go_who_is_not_employed() {
        let mut sim = campaign();
        let employed = sim.world().airline.staff.technicians;
        sim.apply(Command::FireStaff {
            role: "Technician".into(),
            count: employed + 5,
        });
        assert_eq!(sim.world().airline.staff.technicians, employed);
    }

    /// Rivals carry the same fixed cost as the player. Without this the player
    /// would be the only airline in the market paying wages.
    #[test]
    fn rivals_have_a_payroll_too() {
        let sim = campaign();
        for airline in &sim.world().competitors {
            if airline.routes.is_empty() {
                continue;
            }
            assert!(
                competitor_payroll(airline, sim.content()) > Money::ZERO,
                "{} flies routes but pays nobody",
                airline.name
            );
        }
    }

    #[test]
    fn the_requirement_grows_with_the_fleet_and_the_network() {
        let mut sim = campaign();
        let before = requirement(sim.world(), sim.content());
        let fleet_before = sim.world().aircraft.len();
        sim.apply(Command::BuyAircraft {
            type_id: "rj-70".into(),
        });
        assert_eq!(sim.world().aircraft.len(), fleet_before + 1);
        let after_fleet = requirement(sim.world(), sim.content());
        assert!(after_fleet.pilots > before.pilots);
        assert!(after_fleet.cabin > before.cabin);
        assert_eq!(
            after_fleet.ground, before.ground,
            "an aircraft does not by itself add an airport"
        );

        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 120.0,
            daily_frequency: 2,
        });
        assert!(
            requirement(sim.world(), sim.content()).ground > after_fleet.ground,
            "a new destination needs people on the ground there"
        );
    }
}
