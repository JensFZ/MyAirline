//! Buying fuel.
//!
//! For most of this game's life fuel was a constant, which made the largest
//! variable cost an airline has the one thing it never had to think about. The
//! market walks now, and with it comes the decision every real airline makes:
//! carry the risk, or pay somebody to take it.
//!
//! A contract fixes a price for a volume a day over a term. It is a forward,
//! not an option - **take or pay**. Fuel bought and not burned is still bought,
//! which is what makes over-hedging a mistake and not merely a waste. That is
//! the whole shape of the decision: a hedge protects a network you actually
//! fly, and punishes one you planned and did not.
//!
//! The contracts an airline holds are treated as one pool at a
//! volume-weighted price. Two hedges at different prices behave exactly like
//! one hedge at their average, and keeping them separate would only mean
//! deciding which litre came from which supplier - a distinction no ledger
//! would ever show.

use crate::money::Money;
use crate::rng::Stream;
use crate::world::{FuelContract, World};
use sim_content::Content;

/// The volume an airline has under contract for today, and what it pays for
/// it.
pub fn hedge(contracts: &[FuelContract]) -> (f64, f64) {
    let litres: f64 = contracts.iter().map(|c| c.litres_per_day).sum();
    if litres <= 0.0 {
        return (0.0, 0.0);
    }
    let spend: f64 = contracts
        .iter()
        .map(|c| c.litres_per_day * c.price_per_litre)
        .sum();
    (litres, spend / litres)
}

/// What the next `litres` cost, given what has already been burned today.
///
/// Contracted fuel first, at the contracted price, and everything past it at
/// whatever the market is asking. An airline that hedged half its burn pays
/// the market for the other half, which is what a half hedge means.
pub fn cost_of(world: &World, litres: f64) -> f64 {
    let (contracted, price) = hedge(&world.airline.fuel_contracts);
    let burned = world.today.fuel_litres;
    let from_contract = (contracted - burned).clamp(0.0, litres);
    from_contract * price + (litres - from_contract) * world.fuel.spot
}

/// Litres a day the airline has actually been burning lately.
///
/// The number a hedge has to be sized against, and deliberately not the
/// planned one: a fleet never flies its plan. Aircraft sit in maintenance,
/// turnarounds run long, a leg is refused for want of a slot - and sizing a
/// take-or-pay contract on the plan means buying that difference every day and
/// pouring it away. Measured, that gap was a quarter of the bill.
///
/// Falls back to the plan for an airline that has not flown yet, which is the
/// only honest answer before there is any history to average.
pub fn recent_burn(world: &World, content: &Content) -> f64 {
    const WINDOW: usize = 7;
    let recent: Vec<f64> = world
        .history
        .iter()
        .rev()
        .take(WINDOW)
        .map(|day| day.fuel_litres)
        .collect();
    if recent.is_empty() {
        return planned_burn(world, content);
    }
    // Days on which nothing flew count, and have to: they are exactly the days
    // a take-or-pay contract is wasted on, and leaving them out would size the
    // hedge off the good days only.
    recent.iter().sum::<f64>() / recent.len() as f64
}

/// Litres a day the network is on course to burn, if everything flies as
/// scheduled. What the airline is aiming at rather than what it hit.
pub fn planned_burn(world: &World, content: &Content) -> f64 {
    let mut litres = 0.0;
    for (id, route) in world.routes.iter() {
        if !route.active {
            continue;
        }
        for (_, aircraft) in world.aircraft.iter().filter(|(_, a)| a.route == Some(id)) {
            let _ = content;
            litres += sim_econ::fuel::litres(route.distance_km, aircraft.fuel_per_km)
                * (route.daily_frequency * 2) as f64;
        }
    }
    litres
}

/// Books the day's fuel that was contracted and not burned, ages the
/// contracts, and moves the market on.
///
/// Returns what the unburned contract volume cost, for the ledger. It goes on
/// the fuel line rather than a line of its own: it is fuel, bought and wasted,
/// and hiding it somewhere else would let a player over-hedge for years
/// without ever seeing why the fuel bill made no sense.
pub fn end_day(world: &mut World, content: &Content) -> Money {
    let (contracted, price) = hedge(&world.airline.fuel_contracts);
    let unburned = (contracted - world.today.fuel_litres).max(0.0);
    let wasted = Money::from_f64(unburned * price);
    world.airline.cash -= wasted;

    for contract in world.airline.fuel_contracts.iter_mut() {
        contract.days_remaining = contract.days_remaining.saturating_sub(1);
    }
    world
        .airline
        .fuel_contracts
        .retain(|contract| contract.days_remaining > 0);

    for airline in world.competitors.iter_mut() {
        if let Some(hedge) = airline.fuel_hedge.as_mut() {
            hedge.days_remaining = hedge.days_remaining.saturating_sub(1);
            if hedge.days_remaining == 0 {
                airline.fuel_hedge = None;
            }
        }
    }

    step_market(world, content);
    wasted
}

/// One day of the market.
fn step_market(world: &mut World, content: &Content) {
    let shock = world.rngs.gen_range_f32(Stream::Fuel, -1.0, 1.0) as f64;
    world.fuel.spot = sim_econ::fuel::step(world.fuel.spot, shock, &content.economy.fuel);
    world.fuel.history.push(world.fuel.spot);
    // Two years, the same window the day ledger keeps.
    if world.fuel.history.len() > 730 {
        let excess = world.fuel.history.len() - 730;
        world.fuel.history.drain(0..excess);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::{new_campaign, Sim};
    use crate::time::Date;

    fn campaign(seed: u64) -> Sim {
        new_campaign(
            "Fuel Air",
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
    fn the_price_moves_and_stays_inside_its_band() {
        let mut sim = campaign(11);
        let params = &Content::embedded().unwrap().economy.fuel;
        let start = sim.world().fuel.spot;
        let mut lowest = start;
        let mut highest = start;
        for _ in 0..(3 * 365) {
            sim.apply(Command::SkipDay);
            let spot = sim.world().fuel.spot;
            lowest = lowest.min(spot);
            highest = highest.max(spot);
            assert!(
                spot >= params.mean_price * params.floor
                    && spot <= params.mean_price * params.ceiling,
                "{spot} left the band"
            );
        }
        assert!(
            highest / lowest > 1.15,
            "three years should produce a real spread: {lowest} to {highest}"
        );
    }

    #[test]
    fn the_market_is_the_same_market_for_the_same_seed() {
        let mut a = campaign(4);
        let mut b = campaign(4);
        for _ in 0..90 {
            a.apply(Command::SkipDay);
            b.apply(Command::SkipDay);
        }
        assert_eq!(a.world().fuel.spot, b.world().fuel.spot);
        assert_eq!(a.world().fuel.history, b.world().fuel.history);
    }

    #[test]
    fn a_contract_costs_more_than_spot_and_more_again_for_a_longer_term() {
        let content = Content::embedded().unwrap();
        let params = &content.economy.fuel;
        let spot = 0.8;
        assert!(params.contract_price(spot, 30) > spot);
        assert!(params.contract_price(spot, 180) > params.contract_price(spot, 30));
    }

    #[test]
    fn contracted_fuel_is_charged_at_the_contracted_price() {
        let mut sim = campaign(3);
        flying(&mut sim);
        let burn = planned_burn(sim.world(), sim.content());
        assert!(burn > 0.0, "the fixture has to be flying something");

        sim.apply(Command::BuyFuelContract {
            litres_per_day: burn,
            days: 90,
        });
        let (contracted, price) = hedge(&sim.world().airline.fuel_contracts);
        assert!((contracted - burn).abs() < 1.0);

        // Nothing burned yet, so the next litre comes out of the contract.
        assert!((cost_of(sim.world(), 1.0) - price).abs() < 1e-9);
        // And past the contracted volume the market takes over.
        let over = cost_of(sim.world(), contracted + 1.0);
        assert!((over - (contracted * price + sim.world().fuel.spot)).abs() < 1e-6);
    }

    /// The point of the whole mechanic: a hedge is take or pay.
    #[test]
    fn fuel_contracted_and_not_burned_is_still_paid_for() {
        let mut sim = campaign(6);
        // No routes at all, so nothing can possibly be burned.
        sim.apply(Command::BuyFuelContract {
            litres_per_day: 10_000.0,
            days: 30,
        });
        let (_, price) = hedge(&sim.world().airline.fuel_contracts);
        let before = sim.world().airline.cash;
        sim.apply(Command::SkipDay);
        let spent = before - sim.world().airline.cash;
        assert!(
            spent >= Money::from_f64(10_000.0 * price),
            "an unflown hedge still has to be paid: {spent:?}"
        );
    }

    #[test]
    fn a_contract_runs_out() {
        let mut sim = campaign(9);
        flying(&mut sim);
        sim.apply(Command::BuyFuelContract {
            litres_per_day: 100.0,
            days: 2,
        });
        assert_eq!(sim.world().airline.fuel_contracts.len(), 1);
        for _ in 0..3 {
            sim.apply(Command::SkipDay);
        }
        assert!(
            sim.world().airline.fuel_contracts.is_empty(),
            "a two-day contract should not outlive three days"
        );
    }

    #[test]
    fn a_hedge_holds_its_price_while_the_market_moves() {
        let mut sim = campaign(21);
        flying(&mut sim);
        sim.apply(Command::BuyFuelContract {
            litres_per_day: 50_000.0,
            days: 300,
        });
        let fixed = hedge(&sim.world().airline.fuel_contracts).1;
        for _ in 0..200 {
            sim.apply(Command::SkipDay);
        }
        assert_ne!(
            sim.world().fuel.spot,
            fixed,
            "the market should have moved somewhere else by now"
        );
        assert_eq!(
            hedge(&sim.world().airline.fuel_contracts).1,
            fixed,
            "the contract price is fixed - that is what was bought"
        );
    }

    /// The trap this closes: a take-or-pay hedge sized on the plan buys the
    /// difference between the plan and the day every day, and pours it away.
    #[test]
    fn the_burn_to_hedge_against_is_the_one_actually_flown() {
        let mut sim = campaign(15);
        flying(&mut sim);
        let planned = planned_burn(sim.world(), sim.content());
        // With no history at all there is nothing to average, so the plan is
        // the only answer there is.
        assert_eq!(recent_burn(sim.world(), sim.content()), planned);

        for _ in 0..7 {
            sim.apply(Command::SkipDay);
        }
        let flown = recent_burn(sim.world(), sim.content());
        assert!(flown > 0.0, "something has to have been burned by now");

        // Ground the aircraft: too worn to be allowed to depart. A day with no
        // flying is a day a take-or-pay contract is poured away, so it has to
        // pull the number a hedge is sized on down with it.
        let id = sim.world().aircraft.keys().next().unwrap();
        sim.world_mut().aircraft[id].condition = 10.0;
        sim.apply(Command::SkipDay);
        let grounded = recent_burn(sim.world(), sim.content());
        assert!(
            grounded < flown,
            "a day on the ground has to count: {flown} then {grounded}"
        );
        assert!(
            grounded < planned,
            "and the plan is not what the airline burned: {grounded} against {planned}"
        );
    }

    #[test]
    fn a_nonsense_contract_is_refused() {
        let mut sim = campaign(2);
        for command in [
            Command::BuyFuelContract {
                litres_per_day: 0.0,
                days: 30,
            },
            Command::BuyFuelContract {
                litres_per_day: 100.0,
                days: 0,
            },
            Command::BuyFuelContract {
                litres_per_day: 100.0,
                days: 100_000,
            },
        ] {
            let refused = sim.apply(command);
            assert!(
                refused.iter().any(|event| matches!(
                    event,
                    crate::event::Event::CommandRejected {
                        reason: crate::command::Rejection::OutOfRange { .. }
                    }
                )),
                "nonsense should be refused, not silently accepted"
            );
        }
        assert!(sim.world().airline.fuel_contracts.is_empty());
    }
}
