//! Immutable game content: airports, aircraft types and economic parameters.
//!
//! Content is data, not code, so it can be rebalanced without recompiling and
//! later replaced by mods. A starter pack is embedded so the sim can always
//! boot — tests, benchmarks and the web build have no filesystem to read from.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const EMBEDDED_AIRPORTS: &str = include_str!("../../../content/airports.json");
const EMBEDDED_AIRCRAFT_TYPES: &str = include_str!("../../../content/aircraft_types.json");
const EMBEDDED_ECONOMY: &str = include_str!("../../../content/economy.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Airport {
    pub code: String,
    pub name: String,
    pub city: String,
    pub country: String,
    pub lat: f32,
    pub lon: f32,
    /// Rough yearly passenger potential in millions; scales route demand.
    pub catchment: f32,
    /// Landing and ground-handling charge per tonne of aircraft. Real airport
    /// tariffs scale with weight, which is why a regional jet and a wide-body
    /// do not pay the same to use the same runway.
    pub movement_fee_per_tonne: f64,
    /// Charge per departing passenger.
    pub passenger_fee: f64,
    /// Runway length in metres. Aircraft types below this cannot operate here.
    pub runway_m: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AircraftType {
    pub id: String,
    pub name: String,
    pub seats: u32,
    /// Maximum take-off weight in tonnes. Drives the airport movement fee.
    pub mtow_t: f32,
    pub range_km: f32,
    pub cruise_kmh: f32,
    pub fuel_per_km: f32,
    /// Minimum runway the type needs, in metres.
    pub min_runway_m: u32,
    /// List price in currency units.
    pub price: f64,
    /// Minutes on the ground between two legs.
    pub turnaround_min: u32,
    /// First and last year the type can be bought new.
    pub available_from: i32,
    pub available_until: i32,
}

/// Tunable numbers the economy model reads. Kept out of the code so balancing
/// is a data change reviewed on its own.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EconomyParams {
    /// Currency units per litre of jet fuel at campaign start.
    pub fuel_price_per_litre: f64,
    /// Crew cost per block hour and seat.
    pub crew_cost_per_block_hour: f64,
    /// Price elasticity per travel segment; more negative = more price
    /// sensitive.
    pub elasticity: BTreeMap<String, f64>,
    /// Share of total demand per segment; must sum to 1.
    pub segment_share: BTreeMap<String, f64>,
    /// Multiplier per weekday, Monday first.
    pub weekday_profile: [f64; 7],
    /// Multiplier per month, January first.
    pub month_profile: [f64; 12],
    /// Reference fare in currency units per 1000 km that yields ~70 % load at
    /// neutral reputation. The demand model measures prices against this.
    pub reference_fare_per_1000km: f64,
    /// Daily maintenance cost per aircraft as a share of its list price.
    pub daily_maintenance_rate: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("failed to parse {file}: {source}")]
    Parse {
        file: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("content is inconsistent: {0}")]
    Invalid(String),
}

#[derive(Debug, Clone)]
pub struct Content {
    airports: BTreeMap<String, Airport>,
    aircraft_types: BTreeMap<String, AircraftType>,
    pub economy: EconomyParams,
}

impl Content {
    /// The pack shipped with the game. Panics only if the embedded files are
    /// malformed, which a unit test catches before release.
    pub fn embedded() -> Result<Self, ContentError> {
        let airports: Vec<Airport> =
            serde_json::from_str(EMBEDDED_AIRPORTS).map_err(|source| ContentError::Parse {
                file: "airports.json",
                source,
            })?;
        let aircraft_types: Vec<AircraftType> = serde_json::from_str(EMBEDDED_AIRCRAFT_TYPES)
            .map_err(|source| ContentError::Parse {
                file: "aircraft_types.json",
                source,
            })?;
        let economy: EconomyParams =
            serde_json::from_str(EMBEDDED_ECONOMY).map_err(|source| ContentError::Parse {
                file: "economy.json",
                source,
            })?;
        Self::assemble(airports, aircraft_types, economy)
    }

    pub fn assemble(
        airports: Vec<Airport>,
        aircraft_types: Vec<AircraftType>,
        economy: EconomyParams,
    ) -> Result<Self, ContentError> {
        if airports.is_empty() {
            return Err(ContentError::Invalid("no airports".into()));
        }
        if aircraft_types.is_empty() {
            return Err(ContentError::Invalid("no aircraft types".into()));
        }
        let share_sum: f64 = economy.segment_share.values().sum();
        if (share_sum - 1.0).abs() > 1e-6 {
            return Err(ContentError::Invalid(format!(
                "segment shares sum to {share_sum}, expected 1.0"
            )));
        }
        for segment in economy.segment_share.keys() {
            if !economy.elasticity.contains_key(segment) {
                return Err(ContentError::Invalid(format!(
                    "segment '{segment}' has a share but no elasticity"
                )));
            }
        }
        Ok(Self {
            airports: airports.into_iter().map(|a| (a.code.clone(), a)).collect(),
            aircraft_types: aircraft_types
                .into_iter()
                .map(|t| (t.id.clone(), t))
                .collect(),
            economy,
        })
    }

    pub fn airport(&self, code: &str) -> Option<&Airport> {
        self.airports.get(code)
    }

    pub fn aircraft_type(&self, id: &str) -> Option<&AircraftType> {
        self.aircraft_types.get(id)
    }

    pub fn airports(&self) -> impl Iterator<Item = &Airport> {
        self.airports.values()
    }

    pub fn aircraft_types(&self) -> impl Iterator<Item = &AircraftType> {
        self.aircraft_types.values()
    }
}

/// Great-circle distance in kilometres.
pub fn distance_km(from: &Airport, to: &Airport) -> f32 {
    const EARTH_RADIUS_KM: f64 = 6371.0;
    let lat1 = (from.lat as f64).to_radians();
    let lon1 = (from.lon as f64).to_radians();
    let lat2 = (to.lat as f64).to_radians();
    let lon2 = (to.lon as f64).to_radians();
    let dlat = lat2 - lat1;
    let dlon = lon2 - lon1;
    // Haversine: numerically stable for the short legs a regional network is
    // mostly made of, where the plain spherical law of cosines loses precision.
    let a = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    (2.0 * EARTH_RADIUS_KM * a.sqrt().clamp(-1.0, 1.0).asin()) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_pack_loads() {
        let content = Content::embedded().expect("embedded content is valid");
        assert!(content.airports().count() >= 10);
        assert!(content.aircraft_types().count() >= 3);
    }

    #[test]
    fn distances_are_plausible() {
        let content = Content::embedded().unwrap();
        let fra = content.airport("EDDF").unwrap();
        let jfk = content.airport("KJFK").unwrap();
        let d = distance_km(fra, jfk);
        // Frankfurt to New York is about 6200 km.
        assert!((6000.0..6400.0).contains(&d), "got {d} km");
    }

    #[test]
    fn zero_distance_for_same_airport() {
        let content = Content::embedded().unwrap();
        let fra = content.airport("EDDF").unwrap();
        assert!(distance_km(fra, fra) < 1.0);
    }
}
