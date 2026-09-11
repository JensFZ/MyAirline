//! Save games.
//!
//! The world is serialised with postcard — a compact binary format — behind an
//! explicit version byte. Every future format change adds a migration step
//! rather than breaking existing saves; a save that cannot be migrated fails
//! loudly instead of loading a half-understood world.

use crate::world::World;
use serde::{Deserialize, Serialize};

/// Bumped whenever `World`'s serialised shape changes.
///
/// 13 - the world has weather, strikes and shocks of its own.
/// 12 - there is a charter board, and aircraft can be working a job.
/// 11 - fuel has a price that moves, and airlines buy it forward.
/// 10 - airlines advertise, and carry a brand.
/// 9 - the rivals hold gates too, so a reservation belongs to an airline.
/// 8 - airlines build maintenance bays, and a shop visit records whose.
/// 7 - airlines hold gates at airports.
/// 6 - airlines employ people, and aircraft record whether they have a crew.
/// 5 - airlines can carry debt.
/// 4 - the world carries rival airlines.
/// 3 - the day ledger tracks fleet purchases and sales.
/// 2 - flights carry their endpoints and duration, for the live map.
/// 1 - initial shape.
pub const SAVE_VERSION: u16 = 13;

/// The oldest version this build can still read. Everything from here up must
/// either deserialise directly or have a migration step in `load`.
///
/// postcard is positional, so a world with new fields cannot be read from an
/// older file at all - an old save is refused with a clear message rather than
/// parsed into nonsense.
const MIN_SUPPORTED_VERSION: u16 = 13;

const MAGIC: &[u8; 4] = b"AIRL";

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("not an Airline save file")]
    BadMagic,
    #[error("save version {found} is newer than this build supports ({supported})")]
    TooNew { found: u16, supported: u16 },
    #[error("save version {found} is too old to load (oldest supported: {oldest})")]
    TooOld { found: u16, oldest: u16 },
    #[error("save data is corrupt: {0}")]
    Corrupt(postcard::Error),
}

#[derive(Serialize, Deserialize)]
struct Payload {
    world: World,
}

pub fn save(world: &World) -> Result<Vec<u8>, SaveError> {
    let mut bytes = Vec::with_capacity(4096);
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&SAVE_VERSION.to_le_bytes());
    let body = postcard::to_allocvec(&Payload {
        world: world.clone(),
    })
    .map_err(SaveError::Corrupt)?;
    bytes.extend_from_slice(&body);
    Ok(bytes)
}

pub fn load(bytes: &[u8]) -> Result<World, SaveError> {
    if bytes.len() < 6 || &bytes[0..4] != MAGIC {
        return Err(SaveError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version > SAVE_VERSION {
        return Err(SaveError::TooNew {
            found: version,
            supported: SAVE_VERSION,
        });
    }
    // Refusing an unmigratable save is the whole point of the version byte:
    // postcard is a compact positional format, so a mismatched shape does not
    // fail to parse - it parses into nonsense.
    if version < MIN_SUPPORTED_VERSION {
        return Err(SaveError::TooOld {
            found: version,
            oldest: MIN_SUPPORTED_VERSION,
        });
    }
    let payload: Payload = postcard::from_bytes(&bytes[6..]).map_err(SaveError::Corrupt)?;
    Ok(payload.world)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::{new_campaign, Sim};
    use crate::time::Date;
    use sim_content::Content;

    fn played_campaign() -> Sim {
        let mut sim = new_campaign(
            "Save Air",
            "EDDF",
            Date {
                year: 2000,
                month: 6,
                day: 1,
            },
            11,
            Content::embedded().unwrap(),
        )
        .unwrap();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 95.0,
            daily_frequency: 3,
        });
        let snap = sim.snapshot();
        sim.apply(Command::AssignAircraft {
            aircraft_id: snap.aircraft[0].id.clone(),
            route_id: snap.routes[0].id.clone(),
        });
        sim.apply(Command::SkipDay);
        sim
    }

    #[test]
    fn a_save_round_trips() {
        let sim = played_campaign();
        let bytes = save(sim.world()).unwrap();
        let restored = load(&bytes).unwrap();
        assert_eq!(restored.airline.cash, sim.world().airline.cash);
        assert_eq!(restored.time, sim.world().time);
        assert_eq!(restored.aircraft.len(), sim.world().aircraft.len());
        assert_eq!(restored.routes.len(), sim.world().routes.len());
    }

    /// The important one: loading a save and playing on must produce exactly
    /// the same world as never having stopped.
    #[test]
    fn resuming_a_save_continues_identically() {
        let mut uninterrupted = played_campaign();
        let mut resumed = {
            let sim = played_campaign();
            let bytes = save(sim.world()).unwrap();
            Sim::new(load(&bytes).unwrap(), Content::embedded().unwrap())
        };

        for _ in 0..3 {
            uninterrupted.apply(Command::SkipDay);
            resumed.apply(Command::SkipDay);
        }

        assert_eq!(
            uninterrupted.world().airline.cash,
            resumed.world().airline.cash
        );
        assert_eq!(
            uninterrupted.world().history.last().unwrap().passengers,
            resumed.world().history.last().unwrap().passengers
        );
    }

    #[test]
    fn garbage_is_rejected() {
        assert!(matches!(load(b"nope"), Err(SaveError::BadMagic)));
    }

    #[test]
    fn a_save_from_a_dropped_version_is_rejected() {
        let sim = played_campaign();
        let mut bytes = save(sim.world()).unwrap();
        bytes[4] = 1; // the pre-release shape
        assert!(matches!(load(&bytes), Err(SaveError::TooOld { .. })));
    }

    #[test]
    fn a_future_save_is_rejected() {
        let sim = played_campaign();
        let mut bytes = save(sim.world()).unwrap();
        bytes[4] = 99;
        assert!(matches!(load(&bytes), Err(SaveError::TooNew { .. })));
    }
}
