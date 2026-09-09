//! Advertising, and what it is worth.
//!
//! The model lives in `sim_econ::marketing`; this is the part that knows about
//! the world. Two things happen here, once a day, for every airline in the
//! game: the budget is spent, and the brand moves toward the level that budget
//! sustains.
//!
//! The size an airline has to advertise against is the seats it has on sale,
//! not the seats it managed to fly. Using the day's traffic would have made a
//! grounded fleet the cheapest way to build a brand, which is the sort of hole
//! a player finds long before a designer does.

use crate::money::Money;
use crate::world::World;
use sim_content::Content;

/// Seats the player is offering a day, across the active network.
///
/// Counted the same way `market::allocate_day` counts them - assigned aircraft
/// on active routes, both directions - so what the airline advertises against
/// is exactly what it puts on sale.
pub fn daily_seats(world: &World) -> u32 {
    let mut seats = 0;
    for (id, route) in world.routes.iter() {
        if !route.active {
            continue;
        }
        let assigned: u32 = world
            .aircraft
            .iter()
            .filter(|(_, aircraft)| aircraft.route == Some(id))
            .map(|(_, aircraft)| aircraft.seats)
            .sum();
        seats += assigned * route.daily_frequency * 2;
    }
    seats
}

/// What the player's current budget would sustain, given the network it has.
pub fn target(world: &World, content: &Content) -> f32 {
    sim_econ::marketing::brand_target(
        world.airline.marketing_budget.units(),
        daily_seats(world),
        &content.economy.marketing,
    )
}

/// What buying half of what money can buy would cost this airline a day.
pub fn reach_cost(world: &World, content: &Content) -> f64 {
    sim_econ::marketing::reach_cost(daily_seats(world), &content.economy.marketing)
}

/// Spends the day's budget and moves the brand. Returns what was spent, for
/// the ledger.
pub fn spend_day(world: &mut World, content: &Content) -> Money {
    let budget = world.airline.marketing_budget.max(Money::ZERO);
    let target = target(world, content);
    world.airline.brand =
        sim_econ::marketing::brand_step(world.airline.brand, target, &content.economy.marketing);
    world.airline.cash -= budget;
    budget
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::{new_campaign, Sim};
    use crate::time::Date;

    fn campaign() -> Sim {
        new_campaign(
            "Ad Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            5,
            Content::embedded().unwrap(),
        )
        .unwrap()
    }

    fn flying(sim: &mut Sim) {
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

    #[test]
    fn a_bigger_airline_has_more_people_to_reach() {
        let mut sim = campaign();
        let small = reach_cost(sim.world(), sim.content());
        flying(&mut sim);
        let larger = reach_cost(sim.world(), sim.content());
        assert!(
            larger > small,
            "putting seats on sale should cost more to advertise: {small} -> {larger}"
        );
    }

    /// The hole this closes: if reach were measured by the seats actually
    /// flown, parking the fleet would be the cheapest way to build a brand.
    #[test]
    fn grounding_the_fleet_does_not_make_advertising_cheaper() {
        let mut sim = campaign();
        flying(&mut sim);
        let flying_cost = reach_cost(sim.world(), sim.content());
        for _ in 0..3 {
            sim.apply(Command::SkipDay);
        }
        assert_eq!(
            reach_cost(sim.world(), sim.content()),
            flying_cost,
            "what is on sale has not changed, so neither has the audience"
        );
    }

    #[test]
    fn spending_more_buys_less_each_time() {
        let mut sim = campaign();
        flying(&mut sim);
        let seats = daily_seats(sim.world());
        let params = &sim.content().economy.marketing;
        let one = sim_econ::marketing::brand_target(2_000.0, seats, params);
        let two = sim_econ::marketing::brand_target(4_000.0, seats, params);
        let four = sim_econ::marketing::brand_target(8_000.0, seats, params);
        assert!(two > one && four > two, "more money still buys more brand");
        assert!(
            four - two < two - one,
            "but each doubling buys less than the one before: {one} {two} {four}"
        );
        assert!(four < 100.0, "and it never buys everything");
    }

    #[test]
    fn a_brand_drains_when_the_budget_stops() {
        let mut sim = campaign();
        flying(&mut sim);
        sim.apply(Command::SetMarketingBudget { daily: 6_000.0 });
        for _ in 0..60 {
            sim.apply(Command::SkipDay);
        }
        let built = sim.world().airline.brand;
        assert!(built > 20.0, "two months of spending should show: {built}");

        sim.apply(Command::SetMarketingBudget { daily: 0.0 });
        for _ in 0..60 {
            sim.apply(Command::SkipDay);
        }
        let left = sim.world().airline.brand;
        assert!(
            left < built * 0.2,
            "and it should drain away again once nobody is paying: {built} -> {left}"
        );
    }

    #[test]
    fn the_budget_is_owed_every_day_and_shows_in_the_ledger() {
        let mut sim = campaign();
        flying(&mut sim);
        sim.apply(Command::SetMarketingBudget { daily: 5_000.0 });
        sim.apply(Command::SkipDay);
        let day = sim.world().history.last().expect("a closed day");
        assert_eq!(day.marketing_cost, Money::from_units(5_000));
        assert!(
            day.expenses() >= day.marketing_cost,
            "advertising is an operating cost like any other"
        );
    }

    #[test]
    fn a_budget_cannot_be_negative() {
        let mut sim = campaign();
        let refused = sim.apply(Command::SetMarketingBudget { daily: -1.0 });
        assert!(refused.iter().any(|event| matches!(
            event,
            crate::event::Event::CommandRejected {
                reason: crate::command::Rejection::OutOfRange { .. }
            }
        )));
        assert_eq!(sim.world().airline.marketing_budget, Money::ZERO);
    }

    /// The whole point: a brand has to be worth something at the ticket
    /// counter, and only in proportion to what it cost.
    #[test]
    fn a_brand_wins_passengers() {
        let content = Content::embedded().unwrap();
        let offer = |brand: f32| sim_econ::Offer {
            price: 120.0,
            seats: 400,
            reputation: 50.0,
            brand,
            frequency: 3,
        };
        let plain = sim_econ::allocate_passengers(1_000.0, &[offer(0.0)], 412.0, &content.economy);
        let known =
            sim_econ::allocate_passengers(1_000.0, &[offer(100.0)], 412.0, &content.economy);
        assert!(
            known[0] > plain[0],
            "an airline people have heard of should carry more: {plain:?} vs {known:?}"
        );

        // And head to head, where it decides who gets the passenger.
        let split = sim_econ::allocate_passengers(
            1_000.0,
            &[offer(0.0), offer(100.0)],
            412.0,
            &content.economy,
        );
        assert!(
            split[1] > split[0],
            "the advertised airline should win the split: {split:?}"
        );
    }
}
