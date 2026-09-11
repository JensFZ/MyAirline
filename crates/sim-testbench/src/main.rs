//! Headless balancing and performance runner.
//!
//! Simulates a scripted campaign for a number of years and prints per-year
//! metrics plus the tick cost. Run it in CI nightly: balance regressions show
//! up as a drifting number here long before anyone feels them in the game.
//!
//! Usage: `cargo run --release -p sim-testbench -- [years] [seed]`
//! Optional: `--sweep` for the fare curve, `--base` for the hangar comparison,
//! `--ads` for the advertising curve, `--fuel` for what hedging is worth,
//! `--charter` for whether the board is worth an aeroplane, `--scores` for how
//! the rivals rank their options.

use sim_core::{new_campaign, Command, Content, Date};
use std::time::Instant;

/// A fixed opening: two regional routes from the home base, both aircraft
/// working. Deliberately unambitious, so the numbers reflect the economy and
/// not a clever strategy.
const OPENING: &[(&str, &str, f64, u32)] =
    &[("EDDF", "EDDH", 119.0, 4), ("EDDF", "LOWW", 149.0, 3)];

/// The minimum an attentive player would do: overhaul worn aircraft and put
/// idle ones back to work. Without this the fleet grounds itself within a few
/// months and every later year measures nothing.
fn keep_the_fleet_flying(sim: &mut sim_core::Sim) {
    let snap = sim.snapshot();
    let routes: Vec<String> = snap.routes.iter().map(|r| r.id.clone()).collect();
    if routes.is_empty() {
        return;
    }
    for (index, aircraft) in snap.aircraft.iter().enumerate() {
        if aircraft.status != "idle" {
            continue;
        }
        if aircraft.condition < 55.0 {
            sim.apply(Command::SendToMaintenance {
                aircraft_id: aircraft.id.clone(),
            });
            continue;
        }
        if aircraft.route_id.is_none() {
            sim.apply(Command::AssignAircraft {
                aircraft_id: aircraft.id.clone(),
                route_id: routes[index % routes.len()].clone(),
            });
        }
    }
}

/// Prints how a rival ranks its options, bucketed by distance.
///
/// Calibration is guesswork without this: the question is never "does the AI
/// expand" but "which candidates win the ranking", and the answer is a
/// distribution, not a single number.
fn print_candidate_scores(sim: &sim_core::Sim, airline: usize) {
    let content = sim_content::Content::embedded().expect("content");
    let mut candidates = sim_core::market::candidate_report(sim.world(), &content, airline);
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));

    let name = &sim.world().competitors[airline].name;
    println!();
    println!(
        "candidate ranking for {name} ({} options)",
        candidates.len()
    );
    println!(
        "{:>6}  {:>8}  {:>8}  {:>7}  {:>11}  {:>11}  {:>7}  pair",
        "km", "demand", "seats", "rivals", "daily cost", "capex", "score"
    );
    for candidate in candidates.iter().take(12) {
        println!(
            "{:>6.0}  {:>8.0}  {:>8}  {:>7}  {:>11.0}  {:>11.0}  {:>7.3}  {}-{}",
            candidate.option.distance_km,
            candidate.option.demand,
            candidate.option.daily_seats,
            candidate.option.incumbents,
            candidate.option.daily_cost,
            candidate.option.capex,
            candidate.score,
            candidate.plan.origin,
            candidate.plan.destination,
        );
    }

    // The distribution is the point: if every top score is long-haul, short
    // routes are not competing, whatever the individual numbers say.
    let mut buckets = [(0usize, 0.0f64); 5];
    for candidate in &candidates {
        let bucket = match candidate.option.distance_km {
            d if d < 700.0 => 0,
            d if d < 1500.0 => 1,
            d if d < 3000.0 => 2,
            d if d < 6000.0 => 3,
            _ => 4,
        };
        buckets[bucket].0 += 1;
        buckets[bucket].1 = buckets[bucket].1.max(candidate.score);
    }
    println!();
    println!(
        "{:>14}  {:>7}  {:>10}",
        "distance band", "options", "best score"
    );
    for (label, (count, best)) in ["<700", "700-1500", "1500-3000", "3000-6000", ">6000"]
        .iter()
        .zip(buckets)
    {
        println!("{label:>14}  {count:>7}  {best:>10.3}");
    }
}

/// Where the player's own city pairs sit in each rival's ranking.
///
/// The number that actually answers "will the player be attacked": a pair that
/// never reaches the top of anyone's list will never be entered, however good
/// its score looks in isolation.
fn print_player_pair_ranks(sim: &sim_core::Sim) {
    let content = sim_content::Content::embedded().expect("content");
    let snapshot = sim.snapshot();
    println!();
    println!("where the player's pairs rank in each rival's list");
    for (index, airline) in sim.world().competitors.iter().enumerate() {
        if airline.bankrupt {
            continue;
        }
        let mut candidates = sim_core::market::candidate_report(sim.world(), &content, index);
        candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
        let total = candidates.len();

        for route in &snapshot.routes {
            let found = candidates.iter().position(|candidate| {
                let a = candidate.plan.origin.to_string();
                let b = candidate.plan.destination.to_string();
                (a == route.origin && b == route.destination)
                    || (a == route.destination && b == route.origin)
            });
            match found {
                Some(rank) => println!(
                    "  {:<20} {}-{}  rank {}/{}  score {:.3}",
                    airline.name,
                    route.origin,
                    route.destination,
                    rank + 1,
                    total,
                    candidates[rank].score
                ),
                None => println!(
                    "  {:<20} {}-{}  not a candidate (already flown, or unreachable)",
                    airline.name, route.origin, route.destination
                ),
            }
        }
    }
}

/// Runs the same airline at a range of fares and reports what each one does.
///
/// Balancing is guesswork without this. The question is never "is the economy
/// right" but "how does the airline respond to price", and the answer is a
/// curve: load factor should fall as fares rise, and there should be a fare
/// that is clearly too high and one that is clearly too low.
fn price_sweep(years: u32, seed: u64) {
    use sim_content::Content;
    println!();
    println!("price sweep: EDDF-EDDH, one aircraft, {years} year(s) each");
    println!(
        "{:>7}  {:>7}  {:>9}  {:>7}  {:>12}  {:>12}  {:>7}",
        "x ref", "fare", "pax/yr", "load", "revenue/yr", "op result/yr", "margin"
    );

    let content = Content::embedded().expect("content");
    let reference = sim_econ::reference_fare(412.0, &content.economy);

    for multiple in [0.6, 0.8, 1.0, 1.2, 1.5, 2.0] {
        let fare = reference * multiple;
        let mut sim = new_campaign(
            "Sweep Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            seed,
            Content::embedded().expect("content"),
        )
        .expect("campaign starts");

        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: fare,
            daily_frequency: 4,
        });
        let snapshot = sim.snapshot();
        sim.apply(Command::AssignAircraft {
            aircraft_id: snapshot.aircraft[0].id.clone(),
            route_id: snapshot.routes[0].id.clone(),
        });

        for _ in 0..(years * 365) {
            sim.apply(Command::SkipDay);
            // Maintenance only. The general upkeep helper also puts idle
            // aircraft to work, which would pile the whole fleet onto this one
            // pair and measure over-capacity rather than price response.
            let snapshot = sim.snapshot();
            for aircraft in &snapshot.aircraft {
                if aircraft.status == "idle"
                    && aircraft.route_id.is_some()
                    && aircraft.condition < 55.0
                {
                    sim.apply(Command::SendToMaintenance {
                        aircraft_id: aircraft.id.clone(),
                    });
                }
            }
        }

        let history = &sim.world().history;
        let pax: u32 = history.iter().map(|d| d.passengers).sum();
        let seats: u32 = history.iter().map(|d| d.seats_offered).sum();
        let revenue: f64 = history.iter().map(|d| d.revenue.units()).sum();
        let result: f64 = history.iter().map(|d| d.profit().units()).sum();
        let load = if seats == 0 {
            0.0
        } else {
            pax as f64 / seats as f64
        };
        println!(
            "{multiple:>7.1}  {fare:>7.0}  {:>9}  {:>6.1}%  {:>12.0}  {:>12.0}  {:>6.1}%",
            pax / years.max(1),
            load * 100.0,
            revenue / years.max(1) as f64,
            result / years.max(1) as f64,
            if revenue > 0.0 {
                result / revenue * 100.0
            } else {
                0.0
            }
        );
    }
}

/// Runs the same scripted airline with and without a maintenance base.
///
/// The question a hangar poses is arithmetic and nothing else: the building is
/// owed every day, and it pays for itself only out of what it saves on shop
/// visits and out of the hours it hands back to the schedule. Guessing at that
/// is how a facility ends up either free money or decoration, so it is
/// measured here the same way fares are.
fn base_comparison(years: u32, seed: u64) {
    use sim_content::Content;
    println!();
    println!(
        "maintenance base: the same airline with and without one bay at EDDF, {years} year(s) flown"
    );
    // The ledger is trimmed to the last two years, so every column but cash
    // covers that window and not the whole run. Saying "10 years" above a
    // two-year sum is exactly the kind of quietly wrong number this runner
    // exists to catch.
    println!("(costs and result cover the retained window; cash is the whole run)");
    println!(
        "{:>6}  {:>5}  {:>13}  {:>12}  {:>9}  {:>14}  {:>14}",
        "bays", "days", "maintenance", "base cost", "flights", "op result", "cash"
    );

    for bays in [0u32, 1] {
        let mut sim = new_campaign(
            "Base Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            seed,
            Content::embedded().expect("content"),
        )
        .expect("campaign starts");

        for (from, to, price, frequency) in OPENING {
            sim.apply(Command::OpenRoute {
                origin: (*from).into(),
                destination: (*to).into(),
                price: *price,
                daily_frequency: *frequency,
            });
        }
        let snap = sim.snapshot();
        for (aircraft, route) in snap.aircraft.iter().zip(snap.routes.iter()) {
            sim.apply(Command::AssignAircraft {
                aircraft_id: aircraft.id.clone(),
                route_id: route.id.clone(),
            });
        }
        if bays > 0 {
            sim.apply(Command::BuildHangar {
                airport: "EDDF".into(),
                bays,
            });
            assert_eq!(
                sim.world()
                    .airline
                    .hangars
                    .get(&sim_core::ids::AirportId::new("EDDF"))
                    .copied()
                    .unwrap_or(0),
                bays,
                "the bay was not built - the comparison would measure nothing"
            );
        }

        for _ in 0..(years * 365) {
            sim.apply(Command::SkipDay);
            keep_the_fleet_flying(&mut sim);
        }

        let history = &sim.world().history;
        let maintenance: f64 = history.iter().map(|d| d.maintenance_cost.units()).sum();
        let base: f64 = history.iter().map(|d| d.hangar_cost.units()).sum();
        let flights: u32 = history.iter().map(|d| d.flights_completed).sum();
        let result: f64 = history.iter().map(|d| d.profit().units()).sum();
        println!(
            "{bays:>6}  {:>5}  {maintenance:>13.0}  {base:>12.0}  {flights:>9}  {result:>14.0}  {:>14.0}",
            history.len(),
            sim.world().airline.cash.units()
        );
    }
}

/// What a marketing budget actually buys.
///
/// The same question the fare sweep asks, for the other lever: not "does
/// advertising work" but "what does each further thousand a day buy", which is
/// a curve and not a number. Budgets are quoted as multiples of the reach cost
/// (the spend that buys half of what money can buy at this airline's size),
/// because a flat figure would mean something different for every network.
fn ad_sweep(years: u32, seed: u64) {
    for bigger in [false, true] {
        ad_sweep_at(years, seed, bigger);
    }
}

/// One curve. `bigger` buys and crews a second aircraft first, because the
/// answer depends entirely on whether there are empty seats to fill:
/// advertising into a full aeroplane can only ever win back the last few rows.
fn ad_sweep_at(years: u32, seed: u64, bigger: bool) {
    use sim_content::Content;
    println!();
    println!(
        "advertising: EDDF-EDDH and EDDF-LOWW, {years} year(s) each, {}",
        if bigger {
            "with a second aircraft"
        } else {
            "as scripted"
        }
    );
    println!(
        "{:>8}  {:>10}  {:>7}  {:>9}  {:>7}  {:>12}  {:>13}  {:>13}",
        "x reach",
        "budget/day",
        "brand",
        "pax/yr",
        "load",
        "revenue/yr",
        "op result/yr",
        "vs no ads"
    );

    let mut baseline: Option<f64> = None;
    for multiple in [0.0, 0.5, 1.0, 2.0, 4.0] {
        let mut sim = new_campaign(
            "Ad Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            seed,
            Content::embedded().expect("content"),
        )
        .expect("campaign starts");

        for (from, to, price, frequency) in OPENING {
            sim.apply(Command::OpenRoute {
                origin: (*from).into(),
                destination: (*to).into(),
                price: *price,
                daily_frequency: *frequency,
            });
        }
        let snap = sim.snapshot();
        for (aircraft, route) in snap.aircraft.iter().zip(snap.routes.iter()) {
            sim.apply(Command::AssignAircraft {
                aircraft_id: aircraft.id.clone(),
                route_id: route.id.clone(),
            });
        }

        if bigger {
            let before = sim.world().aircraft.len();
            sim.apply(Command::BuyAircraft {
                type_id: "rj-70".into(),
            });
            assert_eq!(
                sim.world().aircraft.len(),
                before + 1,
                "the extra aircraft was refused - the curve would measure the wrong thing"
            );
            // And crew it. An aircraft bought without a roster never departs -
            // the first version of this curve measured an aeroplane standing
            // on the apron costing money, which is a fine thing to know and
            // not what was being asked.
            for role in sim.snapshot().staff {
                if role.required > role.employed {
                    sim.apply(Command::HireStaff {
                        role: role.role.clone(),
                        count: role.required - role.employed,
                    });
                }
            }
            assert_eq!(
                sim.snapshot().uncrewed_aircraft,
                0,
                "the fleet has to be crewed or nothing takes off"
            );
            keep_the_fleet_flying(&mut sim);
        }

        let budget = sim.snapshot().marketing_reach_cost * multiple;
        sim.apply(Command::SetMarketingBudget { daily: budget });
        assert!(
            (sim.snapshot().marketing_budget - budget).abs() < 1.0,
            "the budget was refused - the sweep would measure nothing"
        );

        for _ in 0..(years * 365) {
            sim.apply(Command::SkipDay);
            keep_the_fleet_flying(&mut sim);
        }

        let history = &sim.world().history;
        let days = history.len().max(1) as f64;
        let pax: u32 = history.iter().map(|d| d.passengers).sum();
        let seats: u32 = history.iter().map(|d| d.seats_offered).sum();
        let revenue: f64 = history.iter().map(|d| d.revenue.units()).sum();
        let result: f64 = history.iter().map(|d| d.profit().units()).sum();
        let per_year = result / days * 365.0;
        let delta = match baseline {
            None => {
                baseline = Some(per_year);
                0.0
            }
            Some(plain) => per_year - plain,
        };
        println!(
            "{multiple:>8.1}  {budget:>10.0}  {:>7.1}  {:>9.0}  {:>6.1}%  {:>12.0}  {:>13.0}  {:>13.0}",
            sim.snapshot().brand,
            pax as f64 / days * 365.0,
            if seats == 0 {
                0.0
            } else {
                pax as f64 / seats as f64 * 100.0
            },
            revenue / days * 365.0,
            per_year,
            delta,
        );
    }
}

/// What hedging fuel is worth, and how much of it to buy.
///
/// The wrong question is "does hedging make money" - it should not, on
/// average, because the premium is exactly what a supplier charges for taking
/// the risk. The right question is what it does to the spread: an airline
/// hedges to make bad years survivable, not good ones better.
///
/// The share is the decision, and take-or-pay is why. A contract for the
/// average day's burn still wastes fuel on every below-average day, and buys
/// nothing back on the days above it - so a full hedge is not the safe end of
/// the range, it is its own kind of mistake. Measured across several markets,
/// because with a moving price one run answers nothing.
fn fuel_sweep(years: u32) {
    use sim_content::Content;
    println!();
    println!(
        "fuel: hedging {} different markets, {years} year(s) each",
        SEEDS.len()
    );
    // The spread that matters is between one year and the next inside a
    // single campaign, not between one decade and another: an airline hedges
    // so that a bad year is survivable, and it never gets to run the decade
    // twice. Measuring across markets - the first thing tried here - reported
    // a flat line for every share, because a layered hedge tracks the market
    // over ten years almost exactly and only smooths what happens inside them.
    println!(
        "{:>11}  {:>9}  {:>12}  {:>13}  {:>13}  {:>13}",
        "policy", "contracts", "fuel/yr", "result/yr", "worst year", "best-worst"
    );

    // Four policies rather than four volumes. Always-hedging is insurance and
    // prices like insurance: measured, it narrows the spread by about what the
    // premium costs, which is a fair trade and not a lever. Buying only when
    // the market is cheap against its own history is the thing a player can
    // actually be good at - and it is the same rule the rivals follow, so the
    // player is not being offered a lever nobody else has.
    for (label, share, timed) in [
        ("never", 0.0, false),
        ("always 60%", 0.6, false),
        ("cheap 60%", 0.6, true),
        ("cheap 100%", 1.0, true),
    ] {
        let mut results: Vec<(f64, f64, f64)> = Vec::new();
        let mut fuel_total = 0.0;
        let mut contracts = 0u32;
        for seed in SEEDS {
            let mut sim = new_campaign(
                "Fuel Air",
                "EDDF",
                Date {
                    year: 2000,
                    month: 1,
                    day: 1,
                },
                *seed,
                Content::embedded().expect("content"),
            )
            .expect("campaign starts");

            for (from, to, price, frequency) in OPENING {
                sim.apply(Command::OpenRoute {
                    origin: (*from).into(),
                    destination: (*to).into(),
                    price: *price,
                    daily_frequency: *frequency,
                });
            }
            let snap = sim.snapshot();
            for (aircraft, route) in snap.aircraft.iter().zip(snap.routes.iter()) {
                sim.apply(Command::AssignAircraft {
                    aircraft_id: aircraft.id.clone(),
                    route_id: route.id.clone(),
                });
            }

            let mut yearly: Vec<f64> = Vec::new();
            let mut running = 0.0;
            let mut bought = 0u32;
            for day in 0..(years * 365) {
                // Layered: every quarter, fix a quarter of the target volume
                // for the next year. Four contracts run at once, entered on
                // four different days, so what the airline pays is an average
                // of four markets rather than a bet on one morning - which is
                // the whole difference between a hedging policy and a punt.
                let cheap = sim.snapshot().fuel_spot
                    <= Content::embedded()
                        .expect("content")
                        .economy
                        .fuel
                        .mean_price
                        * 0.95;
                if share > 0.0 && day % 90 == 0 && (!timed || cheap) {
                    let burn = sim.snapshot().fuel_burn_recent;
                    let before = sim.world().airline.fuel_contracts.len();
                    sim.apply(Command::BuyFuelContract {
                        litres_per_day: burn * share / 4.0,
                        days: 360,
                    });
                    assert_eq!(
                        sim.world().airline.fuel_contracts.len(),
                        before + 1,
                        "the contract was refused - the comparison would measure nothing"
                    );
                    bought += 1;
                }
                sim.apply(Command::SkipDay);
                keep_the_fleet_flying(&mut sim);
                if let Some(closed) = sim.world().history.last() {
                    running += closed.profit().units();
                }
                if (day + 1) % 365 == 0 {
                    yearly.push(running);
                    running = 0.0;
                }
            }

            let history = &sim.world().history;
            let days = history.len().max(1) as f64;
            fuel_total += history.iter().map(|d| d.fuel_cost.units()).sum::<f64>() / days * 365.0;
            let worst = yearly.iter().cloned().fold(f64::MAX, f64::min);
            let best = yearly.iter().cloned().fold(f64::MIN, f64::max);
            contracts += bought;
            results.push((
                yearly.iter().sum::<f64>() / yearly.len().max(1) as f64,
                worst,
                best - worst,
            ));
        }

        let count = results.len() as f64;
        println!(
            "{label:>11}  {:>9.1}  {:>12.0}  {:>13.0}  {:>13.0}  {:>13.0}",
            contracts as f64 / SEEDS.len() as f64,
            fuel_total / SEEDS.len() as f64,
            results.iter().map(|r| r.0).sum::<f64>() / count,
            results.iter().map(|r| r.1).sum::<f64>() / count,
            results.iter().map(|r| r.2).sum::<f64>() / count,
        );
    }
}

/// Whether the charter board is worth an aeroplane.
///
/// The board exists to give a spare aircraft something to do, and every
/// standing cost in the game says an idle one is expensive. So the question is
/// not "do charters pay" but "does an aircraft that works the board beat not
/// owning it" - which needs all three arms, because the middle one is the
/// mistake the board is supposed to rescue.
fn charter_sweep(years: u32) {
    use sim_content::Content;
    println!();
    println!("charter board: {years} year(s), one scripted airline");
    println!(
        "{:>22}  {:>9}  {:>13}  {:>13}  {:>13}",
        "fleet", "charters", "charter/yr", "result/yr", "cash at the end"
    );

    for (label, spare, work) in [
        ("as scripted", false, false),
        ("+ idle aircraft", true, false),
        ("+ aircraft on charter", true, true),
    ] {
        let mut sim = new_campaign(
            "Charter Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            20_260_906,
            Content::embedded().expect("content"),
        )
        .expect("campaign starts");

        for (from, to, price, frequency) in OPENING {
            sim.apply(Command::OpenRoute {
                origin: (*from).into(),
                destination: (*to).into(),
                price: *price,
                daily_frequency: *frequency,
            });
        }
        let snap = sim.snapshot();
        for (aircraft, route) in snap.aircraft.iter().zip(snap.routes.iter()) {
            sim.apply(Command::AssignAircraft {
                aircraft_id: aircraft.id.clone(),
                route_id: route.id.clone(),
            });
        }

        if spare {
            let before = sim.world().aircraft.len();
            sim.apply(Command::BuyAircraft {
                type_id: "rj-70".into(),
            });
            assert_eq!(
                sim.world().aircraft.len(),
                before + 1,
                "the spare aircraft was refused - the comparison would measure nothing"
            );
            for role in sim.snapshot().staff {
                if role.required > role.employed {
                    sim.apply(Command::HireStaff {
                        role: role.role.clone(),
                        count: role.required - role.employed,
                    });
                }
            }
        }

        let mut taken = 0u32;
        for _ in 0..(years * 365) {
            if work {
                // Greedy: the best-paying job the fleet can actually fly
                // today. A player would think harder; this is the floor.
                let snapshot = sim.snapshot();
                let best = snapshot
                    .charters
                    .iter()
                    .filter(|charter| !charter.ready_aircraft.is_empty())
                    .max_by(|a, b| a.fee.total_cmp(&b.fee));
                if let Some(charter) = best {
                    let id = charter.id.clone();
                    sim.apply(Command::AcceptCharter {
                        charter_id: id.clone(),
                        aircraft_id: charter.ready_aircraft[0].clone(),
                    });
                    // Count what was actually taken on, not what was tried:
                    // the first version of this counted the attempts, and a
                    // fleet that had quietly stopped being able to fly still
                    // reported five hundred jobs.
                    let accepted = sim
                        .snapshot()
                        .charters
                        .iter()
                        .any(|c| c.id == id && c.aircraft_id.is_some());
                    if accepted {
                        taken += 1;
                    }
                }
            }
            sim.apply(Command::SkipDay);
            // Only the scheduled aircraft is kept flying: putting the spare
            // one on a route would measure a second route rather than the
            // board.
            keep_the_scheduled_fleet_flying(&mut sim);
        }

        let history = &sim.world().history;
        let days = history.len().max(1) as f64;
        let charter: f64 = history.iter().map(|d| d.charter_revenue.units()).sum();
        let result: f64 = history.iter().map(|d| d.profit().units()).sum();
        println!(
            "{label:>22}  {taken:>9}  {:>13.0}  {:>13.0}  {:>13.0}",
            charter / days * 365.0,
            result / days * 365.0,
            sim.world().airline.cash.units(),
        );
    }
}

/// Like `keep_the_fleet_flying`, but it never assigns an aircraft to a route -
/// it only overhauls what is worn. The charter comparison needs the spare
/// aeroplane to stay spare.
fn keep_the_scheduled_fleet_flying(sim: &mut sim_core::Sim) {
    let snap = sim.snapshot();
    for aircraft in &snap.aircraft {
        // Everything worn goes to the shop, spare aircraft included. Leaving
        // the spare one out was how the first run of this comparison ended
        // with an aeroplane too worn to be allowed to depart, quietly taking
        // no more work for eight years.
        if aircraft.status == "idle" && aircraft.condition < 55.0 {
            sim.apply(Command::SendToMaintenance {
                aircraft_id: aircraft.id.clone(),
            });
        }
    }
}

/// Markets to run a comparison across. Fuel is the first thing in the game
/// whose answer depends on which way the dice fell, so one run cannot answer
/// anything about it.
const SEEDS: &[u64] = &[20_260_906, 7, 12_345, 777, 99_991, 4_242];

fn main() {
    let mut args = std::env::args().skip(1);
    let years: u32 = args.next().and_then(|a| a.parse().ok()).unwrap_or(10);
    let seed: u64 = args
        .next()
        .and_then(|a| a.parse().ok())
        .unwrap_or(20_260_906);

    let content = Content::embedded().expect("embedded content");
    let mut sim = new_campaign(
        "Testbench Air",
        "EDDF",
        Date {
            year: 2000,
            month: 1,
            day: 1,
        },
        seed,
        content,
    )
    .expect("campaign starts");

    for (from, to, price, frequency) in OPENING {
        sim.apply(Command::OpenRoute {
            origin: (*from).into(),
            destination: (*to).into(),
            price: *price,
            daily_frequency: *frequency,
        });
    }
    let snap = sim.snapshot();
    for (aircraft, route) in snap.aircraft.iter().zip(snap.routes.iter()) {
        sim.apply(Command::AssignAircraft {
            aircraft_id: aircraft.id.clone(),
            route_id: route.id.clone(),
        });
    }

    println!(
        "{:>5}  {:>14}  {:>14}  {:>14}  {:>7}  {:>10}  {:>7}  {:>7}  {:>6}",
        "year", "cash", "revenue", "profit", "margin", "pax", "load", "wages", "fuel"
    );
    // Fuel is printed per year from here on: a balance figure that drifts for
    // no visible reason is the kind of thing that gets blamed on the demand
    // model for a week.
    let started = Instant::now();
    let total_days = years * 365;

    // Days on which at least one rival flew a pair the player was flying. The
    // end state alone would miss competition that came and went.
    let mut contested_days = 0u32;
    let mut peak_rivals = 0u32;

    for year in 1..=years {
        for _ in 0..365 {
            sim.apply(Command::SkipDay);
            keep_the_fleet_flying(&mut sim);
            let rivals: u32 = sim
                .snapshot()
                .routes
                .iter()
                .map(|route| route.competing_offers)
                .sum();
            if rivals > 0 {
                contested_days += 1;
            }
            peak_rivals = peak_rivals.max(rivals);
        }
        let world = sim.world();
        let recent = &world.history[world.history.len().saturating_sub(365)..];
        let profit: f64 = recent.iter().map(|d| d.profit().units()).sum();
        let pax: u32 = recent.iter().map(|d| d.passengers).sum();
        let seats: u32 = recent.iter().map(|d| d.seats_offered).sum();
        let load = if seats == 0 {
            0.0
        } else {
            pax as f32 / seats as f32
        };
        let revenue: f64 = recent.iter().map(|d| d.revenue.units()).sum();
        // Labour as a share of operating cost is the one anchor the salary
        // numbers can be checked against: a real airline runs around a
        // quarter to a third. Without it, "the wages feel about right" is all
        // anyone can say.
        let expenses: f64 = recent.iter().map(|d| d.expenses().units()).sum();
        let wages: f64 = recent.iter().map(|d| d.staff_cost.units()).sum();
        println!(
            "{year:>5}  {:>14.0}  {revenue:>14.0}  {profit:>14.0}  {:>6.1}%  {pax:>10}  {:>6.1}%  {:>6.1}%  {:>6.2}",
            world.airline.cash.units(),
            if revenue > 0.0 {
                profit / revenue * 100.0
            } else {
                0.0
            },
            load * 100.0,
            if expenses > 0.0 {
                wages / expenses * 100.0
            } else {
                0.0
            },
            world.fuel.spot,
        );
    }

    // What the world did. An incident that never fires is a feature nobody
    // will ever see, and one that fires every week is weather.
    println!();
    println!(
        "incidents still running at the end: {}",
        sim.world().incidents.len()
    );

    // Rivals: the market is only being tested if they actually built networks.
    println!();
    // Debt, payroll and borrowing headroom are here because a rival that
    // stops expanding usually has not stopped wanting to: it has run out of
    // one of the three. Reading that off cash alone is guesswork, and
    // guessing about it has already cost one wrong diagnosis.
    println!(
        "{:<20} {:<18} {:>12} {:>12} {:>10} {:>12} {:>7} {:>9} {:>6} {:>6}  gates",
        "airline",
        "profile",
        "cash",
        "debt",
        "payroll",
        "headroom",
        "routes",
        "pax/day",
        "rep",
        "brand"
    );
    // Brand rides in the same table as reputation because the pair is only
    // legible together: an airline can be well thought of and unheard of, or
    // the other way round, and the two are bought in completely different
    // currencies.
    for airline in &sim.world().competitors {
        let debt = airline
            .loans
            .iter()
            .fold(sim_core::money::Money::ZERO, |sum, loan| {
                sum + loan.outstanding
            });
        let collateral = sim_core::credit::competitor_collateral(airline, sim.content());
        let headroom = sim_core::credit::purchase_headroom(collateral, debt, sim.content());
        println!(
            "{:<20} {:<18} {:>12.0} {:>12.0} {:>10.0} {:>12.0} {:>7} {:>9} {:>6.0} {:>6.0}{}",
            airline.name,
            airline.personality.label(),
            airline.cash.units(),
            debt.units(),
            sim_core::staff::competitor_payroll(airline, sim.content()).units(),
            headroom.units(),
            airline.routes.len(),
            airline.passengers_yesterday,
            airline.reputation,
            airline.brand,
            if airline.bankrupt { "  BANKRUPT" } else { "" },
        );
        // Which rooms a rival has paid to keep free. Without this the effect
        // of the lever is invisible: a gate that is never taken and a gate
        // that is taken everywhere produce the same table.
        if !airline.gates.is_empty() {
            let held: Vec<String> = airline
                .gates
                .iter()
                .map(|(airport, count)| format!("{airport}x{count}"))
                .collect();
            println!("{:<20} gates: {}", "", held.join(" "));
        }
    }

    // Which pairs the rivals actually chose, and where they meet the player.
    let player_pairs: Vec<(String, String)> = sim
        .snapshot()
        .routes
        .iter()
        .map(|r| (r.origin.clone(), r.destination.clone()))
        .collect();
    let mut contested = 0;
    println!();
    for airline in &sim.world().competitors {
        let pairs: Vec<String> = airline
            .routes
            .iter()
            .map(|r| {
                let key = (r.origin.to_string(), r.destination.to_string());
                let hit = player_pairs
                    .iter()
                    .any(|(a, b)| (*a == key.0 && *b == key.1) || (*a == key.1 && *b == key.0));
                if hit {
                    contested += 1;
                }
                format!("{}-{}{}", key.0, key.1, if hit { "*" } else { "" })
            })
            .collect();
        println!("{:<20} {}", airline.name, pairs.join(" "));
    }
    // Airport capacity. Slots only mean anything if the busiest airports
    // actually run out; printing the top of the list is how the numbers in
    // content/airports.json get set against something rather than guessed.
    println!();
    println!(
        "{:<8} {:>9} {:>9} {:>8}  of which the player",
        "airport", "used", "capacity", "load"
    );
    let used = sim_core::slots::usage(sim.world());
    let mine = sim_core::slots::player_usage(sim.world());
    let mut rows: Vec<(String, u32, u32, u32)> = used
        .iter()
        .map(|(airport, count)| {
            (
                airport.to_string(),
                *count,
                sim_core::slots::capacity(sim.content(), *airport),
                mine.get(airport).copied().unwrap_or(0),
            )
        })
        .collect();
    rows.sort_by(|a, b| {
        let la = a.1 as f64 / a.2.max(1) as f64;
        let lb = b.1 as f64 / b.2.max(1) as f64;
        lb.total_cmp(&la)
    });
    for (airport, count, cap, player) in rows.iter().take(10) {
        println!(
            "{airport:<8} {count:>9} {cap:>9} {:>7.0}%  {player}",
            *count as f64 / (*cap).max(1) as f64 * 100.0
        );
    }

    // How competitive the market is as a whole.
    //
    // "Days the player faced a rival" is a knife-edge in this scenario: the
    // scripted player flies two pairs, so the number is close to a coin toss
    // on whether one particular airline happened to open one of them. It swung
    // between 145 and 1540 across rule changes that never touched the player.
    // These three do not: they count what every airline is doing.
    {
        use std::collections::BTreeMap;
        let mut on_pair: BTreeMap<(String, String), u32> = BTreeMap::new();
        let mut note = |a: &str, b: &str| {
            let key = if a < b {
                (a.to_string(), b.to_string())
            } else {
                (b.to_string(), a.to_string())
            };
            *on_pair.entry(key).or_insert(0) += 1;
        };
        for route in &sim.snapshot().routes {
            note(&route.origin, &route.destination);
        }
        for airline in &sim.world().competitors {
            for route in &airline.routes {
                note(&route.origin.to_string(), &route.destination.to_string());
            }
        }
        let pairs = on_pair.len();
        let shared = on_pair.values().filter(|count| **count > 1).count();
        let flown: usize = on_pair.values().map(|count| *count as usize).sum();
        let facing: usize = on_pair
            .values()
            .filter(|c| **c > 1)
            .map(|c| *c as usize)
            .sum();
        let alive = sim
            .world()
            .competitors
            .iter()
            .filter(|a| !a.bankrupt && !a.routes.is_empty())
            .count();
        println!();
        println!(
            "market: {pairs} pairs flown, {shared} of them by more than one airline; \
             {facing} of {flown} services face a competitor; {alive} of {} rivals still trading",
            sim.world().competitors.len()
        );
    }
    println!();
    println!("contested routes (marked *): {contested}");
    println!(
        "days the player faced a rival on one of its pairs: {contested_days} of {total_days} (peak {peak_rivals} rivals)"
    );

    if std::env::args().any(|arg| arg == "--sweep") {
        price_sweep(years.max(1), seed);
    }

    if std::env::args().any(|arg| arg == "--charter") {
        charter_sweep(years.max(1));
    }

    if std::env::args().any(|arg| arg == "--fuel") {
        fuel_sweep(years.max(1));
    }

    if std::env::args().any(|arg| arg == "--ads") {
        ad_sweep(years.max(1), seed);
    }

    if std::env::args().any(|arg| arg == "--base") {
        base_comparison(years.max(1), seed);
    }

    if std::env::args().any(|arg| arg == "--scores") {
        for airline in 0..sim.world().competitors.len() {
            print_candidate_scores(&sim, airline);
        }
        print_player_pair_ranks(&sim);
    }

    let elapsed = started.elapsed();
    let per_day_ms = elapsed.as_secs_f64() * 1000.0 / total_days as f64;
    println!();
    println!(
        "{total_days} days in {:.2} s  ->  {per_day_ms:.3} ms per simulated day",
        elapsed.as_secs_f64()
    );
    // The budget from the architecture plan: a day has to stay well under
    // 100 ms or x16 time acceleration and "skip the day" stop feeling instant.
    if per_day_ms > 100.0 {
        eprintln!("PERFORMANCE BUDGET EXCEEDED: {per_day_ms:.3} ms per day (budget 100 ms)");
        std::process::exit(1);
    }

    let cash = sim.world().airline.cash.units();
    if !cash.is_finite() || cash.abs() > 1e15 {
        eprintln!("BALANCE BROKEN: cash ran away to {cash}");
        std::process::exit(1);
    }
}
