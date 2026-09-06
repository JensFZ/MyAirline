//! Flight operations rules.
//!
//! Deliberately a leaf crate of pure functions: it never touches the world
//! state, only answers questions about it. That keeps the rules trivially
//! testable and leaves `sim-core` as the single place where anything mutates.

use sim_content::{AircraftType, Airport};

/// Why an aircraft cannot fly a given leg. Returned rather than silently
/// skipping the flight, so the UI can explain the grounded aircraft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegBlocker {
    OutOfRange,
    RunwayTooShort { needed_m: u32, available_m: u32 },
    ConditionTooLow,
}

/// Whether `aircraft_type` may fly `distance_km` between these two airports.
pub fn check_leg(
    aircraft_type: &AircraftType,
    condition: f32,
    distance_km: f32,
    origin: &Airport,
    destination: &Airport,
) -> Result<(), LegBlocker> {
    if distance_km > aircraft_type.range_km {
        return Err(LegBlocker::OutOfRange);
    }
    // An aircraft in this state is legally grounded; flying it anyway would be
    // the kind of "clever" shortcut that makes maintenance meaningless.
    if condition < 25.0 {
        return Err(LegBlocker::ConditionTooLow);
    }
    for airport in [origin, destination] {
        if airport.runway_m < aircraft_type.min_runway_m {
            return Err(LegBlocker::RunwayTooShort {
                needed_m: aircraft_type.min_runway_m,
                available_m: airport.runway_m,
            });
        }
    }
    Ok(())
}

/// Block time for one leg in whole minutes, including taxi.
pub fn leg_minutes(distance_km: f32, cruise_kmh: f32) -> u32 {
    const TAXI_MINUTES: f32 = 22.0;
    let airborne = (distance_km / cruise_kmh.max(1.0)) * 60.0;
    (airborne + TAXI_MINUTES).ceil().max(1.0) as u32
}

/// Ground time between two legs. Fuller flights take longer to turn around.
pub fn turnaround_minutes(base_minutes: u32, load_factor: f32) -> u32 {
    let stretch = 1.0 + 0.25 * load_factor.clamp(0.0, 1.0);
    ((base_minutes as f32) * stretch).ceil() as u32
}

/// How much condition one leg costs. Long legs wear an airframe more than
/// short ones, but cycles (each take-off and landing) dominate.
pub fn condition_loss(distance_km: f32) -> f32 {
    0.09 + distance_km * 0.000_02
}

/// How long a shop visit takes, given how run down the aircraft is.
pub fn maintenance_minutes(condition: f32) -> u32 {
    let missing = (100.0 - condition.clamp(0.0, 100.0)).max(0.0);
    (180.0 + missing * 14.0) as u32
}

/// Cost of that shop visit, as a share of the aircraft's list price.
pub fn maintenance_cost(list_price: f64, condition: f32) -> f64 {
    let missing = (100.0 - condition.clamp(0.0, 100.0)).max(0.0) as f64;
    list_price * missing * 0.000_18
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_content::Content;

    fn airports() -> (Airport, Airport) {
        let content = Content::embedded().unwrap();
        (
            content.airport("EDDF").unwrap().clone(),
            content.airport("EDDH").unwrap().clone(),
        )
    }

    fn narrowbody() -> AircraftType {
        Content::embedded()
            .unwrap()
            .aircraft_type("nb-150")
            .unwrap()
            .clone()
    }

    #[test]
    fn a_normal_leg_is_allowed() {
        let (a, b) = airports();
        assert_eq!(check_leg(&narrowbody(), 90.0, 400.0, &a, &b), Ok(()));
    }

    #[test]
    fn range_is_enforced() {
        let (a, b) = airports();
        assert_eq!(
            check_leg(&narrowbody(), 90.0, 9_000.0, &a, &b),
            Err(LegBlocker::OutOfRange)
        );
    }

    #[test]
    fn a_worn_out_aircraft_is_grounded() {
        let (a, b) = airports();
        assert_eq!(
            check_leg(&narrowbody(), 10.0, 400.0, &a, &b),
            Err(LegBlocker::ConditionTooLow)
        );
    }

    #[test]
    fn short_runways_block_big_types() {
        let content = Content::embedded().unwrap();
        let widebody = content.aircraft_type("wb-380").unwrap();
        let fra = content.airport("EDDF").unwrap();
        let dub = content.airport("EIDW").unwrap(); // 2637 m
        assert!(matches!(
            check_leg(widebody, 90.0, 1_300.0, fra, dub),
            Err(LegBlocker::RunwayTooShort { .. })
        ));
    }

    #[test]
    fn leg_time_is_plausible() {
        // Frankfurt to Hamburg, roughly 400 km at 840 km/h: well under an hour
        // airborne, about an hour block.
        let minutes = leg_minutes(400.0, 840.0);
        assert!((45..=70).contains(&minutes), "got {minutes} minutes");
    }

    #[test]
    fn full_flights_turn_slower() {
        assert!(turnaround_minutes(45, 1.0) > turnaround_minutes(45, 0.0));
    }

    #[test]
    fn maintenance_scales_with_wear() {
        assert!(maintenance_minutes(40.0) > maintenance_minutes(95.0));
        assert!(maintenance_cost(50_000_000.0, 40.0) > maintenance_cost(50_000_000.0, 95.0));
    }
}
