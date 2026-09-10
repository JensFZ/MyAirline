//! The charter market.
//!
//! Every standing cost in the game punishes an idle aircraft - upkeep, wages,
//! gates, hangars, advertising - and until now the only answer was a scheduled
//! route, which needs slots at both ends and a market that wants the seats
//! every day. A charter is the other answer: one job, one aeroplane, paid on
//! delivery.
//!
//! Three rules keep it from being free money.
//!
//! **The aeroplane has to be there.** A charter is flown by an idle aircraft
//! standing at the origin with no route of its own. There is no positioning
//! flight, because there is no ferry command and inventing one would hide the
//! decision the mechanic is actually about: where the spare aircraft is.
//!
//! **It is a round trip.** Out and back, ending where it started. A one-way
//! job would strand the aircraft somewhere it has no route to fly, and the
//! player would have no way to get it home.
//!
//! **Accepting is a commitment.** Miss the deadline and the penalty is owed.
//! Without that, taking every offer on the board would be free optionality.

use crate::ids::{AircraftId, AirportId, CharterId};
use crate::money::Money;
use crate::rng::Stream;
use crate::world::{Charter, CharterState, World};
use sim_content::Content;

/// What one job is worth.
///
/// Priced off the same fare curve everything else uses, for the seats actually
/// carried, both ways - then a premium, because a charter buys the whole
/// aeroplane at short notice rather than a seat on a schedule.
pub fn fee(distance_km: f32, passengers: u32, premium: f64, content: &Content) -> Money {
    let fare = sim_econ::reference_fare(distance_km, &content.economy);
    Money::from_f64(fare * passengers as f64 * 2.0 * premium)
}

/// Movements accepted charters are holding at each airport.
///
/// A live job occupies two movements at each end - out and back - for as long
/// as it is on the books. It overstates the duration, since the flying itself
/// is one day, and it is the honest direction to overstate in: a full airport
/// cannot take on work it has no room to fly.
pub fn committed_movements(world: &World, airport: AirportId) -> u32 {
    world
        .charters
        .values()
        .filter(|charter| matches!(charter.state, CharterState::Accepted { .. }))
        .filter(|charter| charter.origin == airport || charter.destination == airport)
        .count() as u32
        * 2
}

/// Whether this aircraft could fly this job, and why not if it could not.
pub fn check(
    world: &World,
    content: &Content,
    charter: &Charter,
    aircraft_id: AircraftId,
) -> Result<(), crate::command::Rejection> {
    use crate::command::Rejection;
    use crate::world::AircraftStatus;

    let aircraft = &world.aircraft[aircraft_id];
    if !matches!(aircraft.status, AircraftStatus::Idle) || aircraft.route.is_some() {
        return Err(Rejection::AircraftBusy);
    }
    if aircraft.charter.is_some() {
        return Err(Rejection::AircraftBusy);
    }
    if !aircraft.crewed {
        return Err(Rejection::AircraftBusy);
    }
    if aircraft.location != charter.origin {
        return Err(Rejection::AircraftElsewhere {
            at: aircraft.location.to_string(),
            needed: charter.origin.to_string(),
        });
    }
    if aircraft.seats < charter.passengers {
        return Err(Rejection::AircraftTooSmall {
            seats: aircraft.seats,
            passengers: charter.passengers,
        });
    }

    let (Some(from), Some(to)) = (
        content.airport(charter.origin.as_str()),
        content.airport(charter.destination.as_str()),
    ) else {
        return Err(Rejection::UnknownAirport {
            code: charter.destination.to_string(),
        });
    };
    let Some(aircraft_type) = content.aircraft_type(&aircraft.type_id) else {
        return Err(Rejection::UnknownAircraftType {
            type_id: aircraft.type_id.clone(),
        });
    };
    // The same check every scheduled leg passes, for the same reasons.
    sim_ops::check_leg(
        aircraft_type,
        aircraft.condition,
        charter.distance_km,
        from,
        to,
    )
    .map_err(|blocker| Rejection::OutOfRange {
        what: match blocker {
            sim_ops::LegBlocker::OutOfRange => "range".into(),
            sim_ops::LegBlocker::RunwayTooShort { .. } => "runway".into(),
            sim_ops::LegBlocker::ConditionTooLow => "condition".into(),
        },
    })?;

    // And the apron has to have room at both ends for a round trip.
    for airport in [charter.origin, charter.destination] {
        // `slots::free` already counts the work in hand, so this asks only
        // whether there is room for two more movements on top of it.
        let free = crate::slots::free(world, content, airport);
        if free < 2 {
            return Err(Rejection::NoSlots {
                airport: airport.to_string(),
                needed: 2,
                available: free,
            });
        }
    }
    Ok(())
}

/// Posts new work, ages what is on the board, and takes the penalty for
/// anything accepted and not delivered.
///
/// Returns what the missed deadlines cost, for the ledger.
pub fn end_day(world: &mut World, content: &Content) -> Money {
    let today = world.time.day();

    // Jobs that ran out of time.
    let mut penalties = Money::ZERO;
    let expired: Vec<CharterId> = world
        .charters
        .iter()
        .filter(|(_, charter)| charter.deadline_day <= today)
        .map(|(id, _)| id)
        .collect();
    for id in expired {
        let charter = &world.charters[id];
        if let CharterState::Accepted { aircraft, .. } = charter.state {
            penalties += charter.penalty;
            if let Some(entry) = world.aircraft.get_mut(aircraft) {
                entry.charter = None;
            }
        }
        world.charters.remove(id);
    }
    world.airline.cash -= penalties;

    take_by_rivals(world, content);
    post_offers(world, content);
    penalties
}

/// Rivals bid for the same work.
///
/// They are simulated at route level and have no aircraft to position, so a
/// rival takes a job when it already serves the origin - which is the same
/// question the player answers by having an aeroplane standing there, asked in
/// the only terms a rival has. The fee lands in its cash net of what the two
/// legs cost it to fly, priced with the same functions the player's cost the
/// player.
fn take_by_rivals(world: &mut World, content: &Content) {
    let params = &content.economy.charter;
    let open: Vec<CharterId> = world
        .charters
        .iter()
        .filter(|(_, charter)| matches!(charter.state, CharterState::Offered))
        .filter(|(_, charter)| charter.posted_day < world.time.day())
        .map(|(id, _)| id)
        .collect();

    for id in open {
        let charter = world.charters[id].clone();
        for index in 0..world.competitors.len() {
            if world.competitors[index].bankrupt {
                continue;
            }
            let serves = world.competitors[index]
                .routes
                .iter()
                .any(|route| route.origin == charter.origin || route.destination == charter.origin);
            if !serves {
                continue;
            }
            if !world
                .rngs
                .chance(Stream::Charter, params.rival_interest as f32)
            {
                continue;
            }
            // What it costs a rival to fly the job: two legs, its own fuel
            // price, the same charges the player pays.
            let cost = world
                .competitors
                .get(index)
                .and_then(|_| content.aircraft_type("nb-150"))
                .map(|aircraft_type| {
                    let per_leg = sim_econ::fuel_cost(
                        charter.distance_km,
                        aircraft_type.fuel_per_km,
                        world.fuel.spot,
                    ) + sim_econ::crew_cost(
                        charter.distance_km,
                        aircraft_type.cruise_kmh,
                        content.economy.crew_cost_per_block_hour,
                    );
                    Money::from_f64(per_leg * 2.0)
                })
                .unwrap_or(Money::ZERO);
            world.competitors[index].cash += charter.fee - cost;
            world.charters.remove(id);
            break;
        }
    }
}

/// New work on the board.
fn post_offers(world: &mut World, content: &Content) {
    let params = &content.economy.charter;
    if world.charters.len() >= params.max_open as usize {
        return;
    }
    if !world
        .rngs
        .chance(Stream::Charter, params.offers_per_day as f32)
    {
        return;
    }

    // Charters start where the aeroplanes are. A broker rings the airline
    // about work it can take, which means work at an airport where it has
    // something standing - so every aircraft's location goes into the draw,
    // and one that is somewhere unusual pulls the board with it. The home base
    // is always in, or an airline whose whole fleet is airborne would see no
    // work at all.
    //
    // Offers used to be drawn from the network instead, and the number of
    // offers made no difference to how many could be flown: with the fleet at
    // one airport and origins spread over three, two thirds of the board was
    // always out of reach.
    let mut origins: Vec<AirportId> = vec![world.airline.home_base];
    for aircraft in world.aircraft.values() {
        origins.push(aircraft.location);
    }
    let origin = origins[world
        .rngs
        .gen_range_f32(Stream::Charter, 0.0, origins.len() as f32)
        as usize
        % origins.len()];
    let Some(from) = content.airport(origin.as_str()) else {
        return;
    };

    // Work the airline could actually fly. A broker knows the fleet: the job
    // is sized to one of the aircraft the airline owns and sent somewhere that
    // aircraft can reach. Drawing passengers and distance out of thin air
    // instead made a board that was almost all scenery - measured, ninety-one
    // jobs in ten years were flyable, and the rest were offers for aeroplanes
    // the player did not have.
    let fleet: Vec<(u32, f32, u32)> = world
        .aircraft
        .values()
        .filter_map(|aircraft| {
            let aircraft_type = content.aircraft_type(&aircraft.type_id)?;
            Some((
                aircraft.seats,
                aircraft_type.range_km,
                aircraft_type.min_runway_m,
            ))
        })
        .collect();
    if fleet.is_empty() {
        return;
    }
    let pick = world
        .rngs
        .gen_range_f32(Stream::Charter, 0.0, fleet.len() as f32) as usize
        % fleet.len();
    let (seats, range_km, min_runway_m) = fleet[pick];

    let airports: Vec<&sim_content::Airport> = content
        .airports()
        .filter(|airport| airport.code != from.code)
        .filter(|airport| airport.runway_m >= min_runway_m)
        .filter(|airport| sim_content::distance_km(from, airport) <= range_km)
        .collect();
    if airports.is_empty() {
        return;
    }
    let to = airports[world
        .rngs
        .gen_range_f32(Stream::Charter, 0.0, airports.len() as f32) as usize
        % airports.len()];

    let distance = sim_content::distance_km(from, to);
    // A group, not a full aeroplane: somewhere between half and all of it.
    let passengers = (seats as f32 * world.rngs.gen_range_f32(Stream::Charter, 0.55, 1.0))
        .round()
        .max(1.0) as u32;
    let spread = world.rngs.gen_range_f32(
        Stream::Charter,
        (1.0 - params.fee_spread) as f32,
        (1.0 + params.fee_spread) as f32,
    ) as f64;
    let fee = fee(distance, passengers, params.fee_premium * spread, content);
    let days = world.rngs.gen_range_f32(
        Stream::Charter,
        params.min_days as f32,
        params.max_days as f32,
    ) as u32;

    world.charters.insert(Charter {
        origin,
        destination: AirportId::new(&to.code),
        distance_km: distance,
        passengers,
        fee,
        penalty: Money::from_f64(fee.units() * params.penalty_share),
        posted_day: world.time.day(),
        deadline_day: world.time.day() + days.max(1),
        state: CharterState::Offered,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::{new_campaign, Sim};
    use crate::time::Date;

    fn campaign(seed: u64) -> Sim {
        new_campaign(
            "Charter Air",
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

    /// Puts one job on the board by hand, so a test does not depend on what the
    /// generator happened to draw.
    fn post(sim: &mut Sim, destination: &str, passengers: u32, days: u32) -> CharterId {
        let content = Content::embedded().unwrap();
        let from = content.airport("EDDF").unwrap();
        let to = content.airport(destination).unwrap();
        let distance = sim_content::distance_km(from, to);
        let fee = fee(distance, passengers, 1.35, &content);
        let day = sim.world().time.day();
        sim.world_mut().charters.insert(Charter {
            origin: AirportId::new("EDDF"),
            destination: AirportId::new(destination),
            distance_km: distance,
            passengers,
            fee,
            penalty: Money::from_f64(fee.units() * 0.5),
            posted_day: day,
            deadline_day: day + days,
            state: CharterState::Offered,
        })
    }

    fn spare_aircraft(sim: &Sim) -> AircraftId {
        sim.world()
            .aircraft
            .iter()
            .find(|(_, aircraft)| aircraft.route.is_none())
            .map(|(id, _)| id)
            .expect("the starter fleet has an unassigned aircraft")
    }

    #[test]
    fn an_idle_aircraft_can_fly_a_charter_and_comes_home_paid() {
        let mut sim = campaign(3);
        let charter = post(&mut sim, "EDDH", 60, 6);
        let aircraft = spare_aircraft(&sim);
        let before = sim.world().airline.cash;
        let fee = sim.world().charters[charter].fee;

        assert_eq!(
            crate::charter::check(
                sim.world(),
                sim.content(),
                &sim.world().charters[charter],
                aircraft
            ),
            Ok(())
        );
        sim.apply(Command::AcceptCharter {
            charter_id: crate::bridge_id::encode(charter),
            aircraft_id: crate::bridge_id::encode(aircraft),
        });
        assert!(matches!(
            sim.world().charters[charter].state,
            CharterState::Accepted { .. }
        ));

        // Two days is more than enough for a round trip to Hamburg.
        sim.apply(Command::SkipDay);
        sim.apply(Command::SkipDay);

        assert!(
            sim.world().charters.get(charter).is_none(),
            "a delivered job leaves the board"
        );
        assert_eq!(
            sim.world().aircraft[aircraft].location,
            AirportId::new("EDDF"),
            "the aircraft has to come home, or it is stranded"
        );
        assert!(sim.world().aircraft[aircraft].charter.is_none());
        // The fee lands, once, on the day the aircraft comes home - and it is
        // both takings and a memo, so the finance screen can separate work
        // from schedule without counting it twice.
        let paid: Money = sim
            .world()
            .history
            .iter()
            .map(|day| day.charter_revenue)
            .fold(Money::ZERO, |sum, day| sum + day);
        assert_eq!(paid, fee);
        assert_eq!(
            sim.world()
                .history
                .iter()
                .map(|day| day.revenue)
                .fold(Money::ZERO, |sum, day| sum + day),
            fee,
            "a charter is the only revenue an airline with no routes has"
        );
        let _ = before;
    }

    #[test]
    fn a_charter_pays_better_than_the_aircraft_sitting_still() {
        let mut idle = campaign(8);
        let mut working = campaign(8);
        let charter = post(&mut working, "LEMD", 60, 6);
        let aircraft = spare_aircraft(&working);
        working.apply(Command::AcceptCharter {
            charter_id: crate::bridge_id::encode(charter),
            aircraft_id: crate::bridge_id::encode(aircraft),
        });
        for _ in 0..4 {
            idle.apply(Command::SkipDay);
            working.apply(Command::SkipDay);
        }
        assert!(
            working.world().airline.cash > idle.world().airline.cash,
            "flying the job has to beat leaving the aeroplane on the apron"
        );
    }

    #[test]
    fn a_job_the_aircraft_cannot_reach_is_refused() {
        let mut sim = campaign(5);
        // Tokyo is far outside a regional jet's range.
        let charter = post(&mut sim, "RJTT", 60, 6);
        let aircraft = spare_aircraft(&sim);
        assert!(matches!(
            crate::charter::check(
                sim.world(),
                sim.content(),
                &sim.world().charters[charter],
                aircraft
            ),
            Err(crate::command::Rejection::OutOfRange { .. })
        ));
    }

    #[test]
    fn a_job_bigger_than_the_aircraft_is_refused() {
        let mut sim = campaign(5);
        let charter = post(&mut sim, "EDDH", 300, 6);
        let aircraft = spare_aircraft(&sim);
        assert!(matches!(
            crate::charter::check(
                sim.world(),
                sim.content(),
                &sim.world().charters[charter],
                aircraft
            ),
            Err(crate::command::Rejection::AircraftTooSmall { .. })
        ));
    }

    #[test]
    fn an_aircraft_somewhere_else_cannot_take_the_job() {
        let mut sim = campaign(5);
        let charter = post(&mut sim, "EDDH", 60, 6);
        let aircraft = spare_aircraft(&sim);
        sim.world_mut().aircraft[aircraft].location = AirportId::new("LEMD");
        assert!(matches!(
            crate::charter::check(
                sim.world(),
                sim.content(),
                &sim.world().charters[charter],
                aircraft
            ),
            Err(crate::command::Rejection::AircraftElsewhere { .. })
        ));
    }

    /// The commitment. Without it, accepting everything on the board would be
    /// free optionality.
    #[test]
    fn a_missed_deadline_costs_the_penalty() {
        let mut sim = campaign(7);
        let charter = post(&mut sim, "LEMD", 60, 2);
        let penalty = sim.world().charters[charter].penalty;
        let aircraft = spare_aircraft(&sim);
        sim.apply(Command::AcceptCharter {
            charter_id: crate::bridge_id::encode(charter),
            aircraft_id: crate::bridge_id::encode(aircraft),
        });
        // Ground it so the job cannot be flown, and let the clock run out.
        sim.world_mut().aircraft[aircraft].crewed = false;
        let before = sim.world().airline.cash;
        for _ in 0..3 {
            sim.apply(Command::SkipDay);
        }
        assert!(sim.world().charters.get(charter).is_none());
        assert!(
            before - sim.world().airline.cash >= penalty,
            "the penalty is owed when the work is not delivered"
        );
        assert!(
            sim.world().aircraft[aircraft].charter.is_none(),
            "and the aircraft is released rather than left booked forever"
        );
    }

    #[test]
    fn work_appears_on_the_board_over_time() {
        let mut sim = campaign(12);
        for _ in 0..60 {
            sim.apply(Command::SkipDay);
        }
        assert!(
            !sim.world().charters.is_empty(),
            "two months should have produced some work"
        );
        for (_, charter) in sim.world().charters.iter() {
            assert!(charter.passengers > 0);
            assert!(charter.fee > Money::ZERO);
            assert!(charter.deadline_day > charter.posted_day);
        }
    }

    #[test]
    fn the_board_is_the_same_board_for_the_same_seed() {
        let mut a = campaign(21);
        let mut b = campaign(21);
        for _ in 0..90 {
            a.apply(Command::SkipDay);
            b.apply(Command::SkipDay);
        }
        let one: Vec<String> = a
            .snapshot()
            .charters
            .iter()
            .map(|c| format!("{}{}{}{}", c.origin, c.destination, c.passengers, c.fee))
            .collect();
        let two: Vec<String> = b
            .snapshot()
            .charters
            .iter()
            .map(|c| format!("{}{}{}{}", c.origin, c.destination, c.passengers, c.fee))
            .collect();
        assert_eq!(one, two);
    }
}
