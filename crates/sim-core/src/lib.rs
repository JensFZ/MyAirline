//! The airline simulation core.
//!
//! Headless and free of any engine, framework or I/O: the same code runs in
//! the desktop shell, inside a WebAssembly worker in the browser and in the
//! headless test bench. Time only ever advances because someone asked it to,
//! and every random draw comes from a seeded stream, so a campaign is fully
//! reproducible from its seed and command list.

pub mod bridge_id;
pub mod catalog;
pub mod charter;
pub mod command;
pub mod credit;
pub mod event;
pub mod finance;
pub mod fuel;
pub mod hangars;
pub mod ids;
pub mod incidents;
pub mod market;
pub mod marketing;
pub mod money;
pub mod rng;
pub mod save;
pub mod sim;
pub mod slot;
pub mod slots;
pub mod snapshot;
pub mod staff;
pub mod time;
pub mod world;

pub use catalog::Catalog;
pub use command::{Command, Rejection};
pub use event::Event;
pub use finance::FinanceReport;
pub use sim::{new_campaign, Sim};
pub use slot::{autosave_slot, validate_slot, SaveSlotView};
pub use snapshot::Snapshot;
pub use time::Date;

/// Re-exported so downstream crates do not have to depend on `sim-content`
/// directly just to boot a campaign.
pub use sim_content::Content;

#[cfg(test)]
mod determinism {
    use super::*;
    use crate::command::Command;

    /// The guarantee the whole architecture rests on: same seed, same
    /// commands, same world. If this ever fails, replays, save resumption and
    /// reproducible bug reports all quietly stop working.
    #[test]
    fn identical_inputs_produce_identical_worlds() {
        let run = || {
            let mut sim = new_campaign(
                "Determinism Air",
                "EDDF",
                Date {
                    year: 2000,
                    month: 1,
                    day: 1,
                },
                20_250_906,
                Content::embedded().unwrap(),
            )
            .unwrap();

            for (from, to, price, freq) in [
                ("EDDF", "EDDH", 89.0, 4u32),
                ("EDDF", "EGLL", 129.0, 3),
                ("EDDF", "LEBL", 149.0, 2),
            ] {
                sim.apply(Command::OpenRoute {
                    origin: from.into(),
                    destination: to.into(),
                    price,
                    daily_frequency: freq,
                });
            }
            let snap = sim.snapshot();
            for (aircraft, route) in snap.aircraft.iter().zip(snap.routes.iter()) {
                sim.apply(Command::AssignAircraft {
                    aircraft_id: aircraft.id.clone(),
                    route_id: route.id.clone(),
                });
            }
            for _ in 0..90 {
                sim.apply(Command::SkipDay);
            }
            save::save(sim.world()).unwrap()
        };

        assert_eq!(run(), run(), "two identical runs diverged");
    }

    /// Plan §7's acceptance criterion, literally: same seed, same commands,
    /// byte-identical snapshot hash after 365 simulated days.
    #[test]
    fn identical_inputs_produce_identical_hash_after_365_days() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let run = || {
            let mut sim = new_campaign(
                "Determinism Air",
                "EDDF",
                Date {
                    year: 2000,
                    month: 1,
                    day: 1,
                },
                20_250_906,
                Content::embedded().unwrap(),
            )
            .unwrap();

            for (from, to, price, freq) in [
                ("EDDF", "EDDH", 89.0, 4u32),
                ("EDDF", "EGLL", 129.0, 3),
                ("EDDF", "LEBL", 149.0, 2),
            ] {
                sim.apply(Command::OpenRoute {
                    origin: from.into(),
                    destination: to.into(),
                    price,
                    daily_frequency: freq,
                });
            }
            let snap = sim.snapshot();
            for (aircraft, route) in snap.aircraft.iter().zip(snap.routes.iter()) {
                sim.apply(Command::AssignAircraft {
                    aircraft_id: aircraft.id.clone(),
                    route_id: route.id.clone(),
                });
            }
            for _ in 0..365 {
                sim.apply(Command::SkipDay);
            }
            let bytes = save::save(sim.world()).unwrap();
            let mut hasher = DefaultHasher::new();
            bytes.hash(&mut hasher);
            hasher.finish()
        };

        assert_eq!(
            run(),
            run(),
            "365-day snapshot hash diverged between identical runs"
        );
    }

    #[test]
    fn different_seeds_diverge() {
        let run = |seed: u64| {
            let mut sim = new_campaign(
                "Seed Air",
                "EDDF",
                Date {
                    year: 2000,
                    month: 1,
                    day: 1,
                },
                seed,
                Content::embedded().unwrap(),
            )
            .unwrap();
            sim.apply(Command::OpenRoute {
                origin: "EDDF".into(),
                destination: "EDDH".into(),
                price: 89.0,
                daily_frequency: 4,
            });
            let snap = sim.snapshot();
            sim.apply(Command::AssignAircraft {
                aircraft_id: snap.aircraft[0].id.clone(),
                route_id: snap.routes[0].id.clone(),
            });
            for _ in 0..30 {
                sim.apply(Command::SkipDay);
            }
            sim.world().airline.cash
        };
        assert_ne!(run(1), run(2), "seeds should produce different outcomes");
    }
}
