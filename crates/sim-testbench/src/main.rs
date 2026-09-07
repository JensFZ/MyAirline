//! Headless balancing and performance runner.
//!
//! Simulates a scripted campaign for a number of years and prints per-year
//! metrics plus the tick cost. Run it in CI nightly: balance regressions show
//! up as a drifting number here long before anyone feels them in the game.
//!
//! Usage: `cargo run --release -p sim-testbench -- [years] [seed]`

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
        "{:>5}  {:>14}  {:>14}  {:>10}  {:>7}  {:>8}",
        "year", "cash", "profit", "pax", "load", "flights"
    );
    let started = Instant::now();
    let total_days = years * 365;

    for year in 1..=years {
        for _ in 0..365 {
            sim.apply(Command::SkipDay);
            keep_the_fleet_flying(&mut sim);
        }
        let world = sim.world();
        let recent = &world.history[world.history.len().saturating_sub(365)..];
        let profit: f64 = recent.iter().map(|d| d.profit().units()).sum();
        let pax: u32 = recent.iter().map(|d| d.passengers).sum();
        let flights: u32 = recent.iter().map(|d| d.flights_completed).sum();
        let seats: u32 = recent.iter().map(|d| d.seats_offered).sum();
        let load = if seats == 0 {
            0.0
        } else {
            pax as f32 / seats as f32
        };
        println!(
            "{year:>5}  {:>14.0}  {:>14.0}  {pax:>10}  {:>6.1}%  {flights:>8}",
            world.airline.cash.units(),
            profit,
            load * 100.0
        );
    }

    // Rivals: the market is only being tested if they actually built networks.
    println!();
    println!(
        "{:<20} {:<18} {:>12} {:>7} {:>9} {:>6}",
        "airline", "profile", "cash", "routes", "pax/day", "rep"
    );
    for airline in &sim.world().competitors {
        println!(
            "{:<20} {:<18} {:>12.0} {:>7} {:>9} {:>6.0}{}",
            airline.name,
            airline.personality.label(),
            airline.cash.units(),
            airline.routes.len(),
            airline.passengers_yesterday,
            airline.reputation,
            if airline.bankrupt { "  BANKRUPT" } else { "" },
        );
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
    println!("contested routes (marked *): {contested}");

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
