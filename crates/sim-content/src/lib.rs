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
const EMBEDDED_COMPETITORS: &str = include_str!("../../../content/competitors.json");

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
    /// Aircraft movements the airport can handle in a day, counting each
    /// departure and each arrival separately.
    ///
    /// Capacity is the scarcity the network model was missing. Without it an
    /// airport is an infinite hole that any number of airlines can pour
    /// frequency into, so a busy city pair never runs out of anything but
    /// passengers - and a hub is worth no more than the demand around it.
    pub daily_slots: u32,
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

/// A rival airline as the content pack describes it. Its network is not
/// authored — it builds one from its base using the same decision rules it
/// uses for the rest of the campaign, so a modded competitor behaves like a
/// shipped one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompetitorSeed {
    pub name: String,
    /// Must name a variant of `sim_ai::Personality`.
    pub personality: String,
    /// Home airport code.
    pub base: String,
    pub cash: f64,
    /// 0..=100.
    pub reputation: f32,
}

/// Everything about people. See `sim_econ::staff` for what these do.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaffParams {
    /// Crews an aircraft needs to be operated through a day. More than one,
    /// because a crew cannot fly every rotation: duty limits and days off are
    /// what make an aircraft cost several people rather than two.
    pub crews_per_aircraft: f64,
    pub pilots_per_crew: f64,
    /// One cabin crew member per this many seats, roughly the real rule.
    pub seats_per_cabin_crew: f64,
    pub technicians_per_aircraft: f64,
    /// Ground staff needed at each airport the airline serves.
    pub ground_per_airport: f64,
    pub daily_salary: StaffSalaries,
    /// Days of salary a new hire costs to recruit, and days of salary paid to
    /// let someone go. Together they are what stops the payroll from being a
    /// dial the player turns freely every morning.
    pub recruitment_days: f64,
    pub severance_days: f64,
    /// Reputation points the airline gives up while short of ground staff.
    pub understaffed_reputation_penalty: f32,
    /// How much of an aircraft's wear a full technician roster prevents.
    pub technician_condition_relief: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaffSalaries {
    pub pilot: f64,
    pub cabin: f64,
    pub technician: f64,
    pub ground: f64,
}

/// Gates: the only way an airline can do anything about a full airport.
///
/// A gate does not create capacity - nobody builds a runway by leasing a
/// stand. It reserves movements the airport already has, so rivals cannot take
/// them first. That is why it costs money on a day it carries nobody: what is
/// being bought is the room to grow later.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GateParams {
    /// Movements a day one gate reserves.
    pub movements_per_gate: u32,
    /// A gate at a large airport costs more to take on and more to hold, which
    /// is what stops the answer from always being "lease everywhere".
    pub setup_cost_base: f64,
    pub setup_cost_per_catchment: f64,
    pub daily_lease_base: f64,
    pub daily_lease_per_catchment: f64,
}

impl GateParams {
    pub fn setup_cost(&self, catchment: f32) -> f64 {
        self.setup_cost_base + self.setup_cost_per_catchment * catchment as f64
    }

    pub fn daily_lease(&self, catchment: f32) -> f64 {
        self.daily_lease_base + self.daily_lease_per_catchment * catchment as f64
    }
}

/// Hangars: the airline's own maintenance base.
///
/// A shop visit is available anywhere - there is always somebody who will sell
/// one - but it is bought at arm's length, at the going rate and on the
/// provider's schedule. A hangar of your own is the same work done in-house:
/// cheaper, and quicker, because the aircraft is not queuing behind somebody
/// else's fleet.
///
/// What it buys is therefore not a new ability but a better price on one the
/// airline already has, bounded by how many bays there are. Bays are the
/// scarce part: an airport only has so much room to build on, and a bay with
/// an aircraft in it is not available for the next one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HangarParams {
    /// Bays even the smallest airport will allow, and how many more each unit
    /// of catchment is worth. A base is a building on land the airport has.
    pub bays_base: u32,
    pub bays_per_catchment: f32,
    /// Building one bay, and holding it for a day. Land near a large airport
    /// is dearer, so both scale with catchment.
    pub build_cost_base: f64,
    pub build_cost_per_catchment: f64,
    pub daily_upkeep_base: f64,
    pub daily_upkeep_per_catchment: f64,
    /// What an in-house visit costs and takes, as a share of the bought-in
    /// one. Both below 1: the saving is the whole reason to build.
    pub in_house_cost_share: f64,
    pub in_house_time_share: f32,
    /// Condition at which an idle aircraft standing at one of the airline's
    /// own bases is taken in without being asked.
    ///
    /// Comfortably above the 25 at which an aircraft is grounded: the point of
    /// a base is that the fleet does not quietly grind down to unflyable while
    /// the player is looking at the network screen.
    pub auto_maintenance_below: f32,
}

impl HangarParams {
    /// The most bays this airport will ever allow.
    pub fn max_bays(&self, catchment: f32) -> u32 {
        self.bays_base + (catchment * self.bays_per_catchment) as u32
    }

    pub fn build_cost(&self, catchment: f32) -> f64 {
        self.build_cost_base + self.build_cost_per_catchment * catchment as f64
    }

    pub fn daily_upkeep(&self, catchment: f32) -> f64 {
        self.daily_upkeep_base + self.daily_upkeep_per_catchment * catchment as f64
    }
}

/// Advertising. See `sim_econ::marketing` for what the numbers mean.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketingParams {
    /// Daily spend that buys half of what money can buy, for an airline
    /// offering no seats at all - the cost of being heard of at all.
    pub minimum_reach_cost: f64,
    /// And what each seat a day on sale adds to it. Reach scales with the
    /// airline, or a large one would buy a national brand at regional prices.
    pub reach_cost_per_seat: f64,
    /// How much of the gap to the sustainable level a brand closes in a day.
    /// The same in both directions.
    pub response_rate: f32,
    /// What a full brand is worth in the choice model. A third of what the
    /// span of reputation is worth: money buys being known, not being good.
    pub max_utility: f64,
}

/// Things the world does to an airline. See `sim_core::incidents`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncidentParams {
    /// Chance per day of each kind. Small numbers: an incident that happens
    /// every week is weather, not an event.
    pub airport_chance: f64,
    pub fuel_chance: f64,
    pub demand_chance: f64,
    /// The share of an airport's movements a disruption takes away.
    pub airport_severity_min: f32,
    pub airport_severity_max: f32,
    pub airport_days_min: u32,
    pub airport_days_max: u32,
    /// How far a shock moves the fuel price, and how often it moves it up
    /// rather than down. Above half: bad news travels more.
    pub fuel_size_min: f32,
    pub fuel_size_max: f32,
    pub fuel_up_share: f64,
    /// How long a shock stays in the feed. The price move itself is instant.
    pub fuel_notice_days: u32,
    /// How much extra traffic a surge puts on a pair, as a share.
    pub demand_severity_min: f32,
    pub demand_severity_max: f32,
    pub demand_days_min: u32,
    pub demand_days_max: u32,
}

/// The charter market. See `sim_core::charter`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharterParams {
    /// Chance of a new job appearing on any given day, and the most that can
    /// be waiting at once. Jobs are sized to the aircraft the airline owns, so
    /// how many are worth posting depends on the fleet rather than on a range
    /// of passenger counts. A board nobody clears would stop being a decision.
    pub offers_per_day: f64,
    pub max_open: u32,
    /// What a charter pays over the scheduled fare for the same seats. A
    /// charter buys the whole aeroplane at short notice, so it pays more - and
    /// how much more is the whole reason to take one.
    pub fee_premium: f64,
    pub fee_spread: f64,
    /// The share of the fee owed if the work is accepted and not delivered.
    pub penalty_share: f64,
    pub min_days: u32,
    pub max_days: u32,
    /// Chance per day that a rival already serving the origin takes the job.
    pub rival_interest: f64,
}

/// The fuel market. See `sim_econ::fuel`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FuelParams {
    /// The price the market wanders around, per litre.
    pub mean_price: f64,
    /// How much of the gap back to the mean is closed in a day. A slow pull:
    /// fuel spends months away from its average, which is exactly why an
    /// airline hedges rather than waiting it out.
    pub reversion: f64,
    /// The size of a day's move, as a share of the current price.
    pub volatility: f64,
    /// How far the price may wander, as multiples of the mean. A band rather
    /// than a free walk: an unbounded series eventually produces a year that
    /// is not a fuel shock but a broken economy.
    pub floor: f64,
    pub ceiling: f64,
    /// What a supplier charges above spot for fixing a price, per 30 days of
    /// term. Certainty is the product being sold, and it is not free.
    pub contract_premium_per_month: f64,
    /// The longest term on offer.
    pub max_contract_days: u32,
}

impl FuelParams {
    /// What a supplier quotes today for a fixed price over `days`.
    pub fn contract_price(&self, spot: f64, days: u32) -> f64 {
        spot * (1.0 + self.contract_premium_per_month * days as f64 / 30.0)
    }
}

/// Tunable numbers the economy model reads. Kept out of the code so balancing
/// is a data change reviewed on its own.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EconomyParams {
    /// Currency units per litre of jet fuel at campaign start. The market
    /// walks away from here on day one - see `fuel`.
    pub fuel_price_per_litre: f64,
    /// Crew cost per block hour and seat.
    pub crew_cost_per_block_hour: f64,
    /// Price elasticity per travel segment, used to split travellers across
    /// competing offers; more negative = more price sensitive.
    pub elasticity: BTreeMap<String, f64>,
    /// How the size of the whole market responds to the fares on offer, as
    /// opposed to how travellers choose between them.
    ///
    /// Two separate effects, and the model needs both. A logit alone saturates:
    /// a monopolist raising fares loses share to "not flying" far too slowly,
    /// so revenue rises without limit and overcharging is never punished.
    pub market_elasticity: f64,
    /// Share of total demand per segment; must sum to 1.
    pub segment_share: BTreeMap<String, f64>,
    /// Multiplier per weekday, Monday first.
    pub weekday_profile: [f64; 7],
    /// Multiplier per month, January first.
    pub month_profile: [f64; 12],
    /// The fare curve: `base + rate * km^exponent`.
    ///
    /// Deliberately not a straight line per 1000 km. Real yield per kilometre
    /// falls steeply with distance - a 5000 km ticket is nowhere near five
    /// times a 1000 km one - and a linear curve makes long routes look several
    /// times more profitable than they are, which is exactly how an airline
    /// ends up flying nothing but long-haul.
    pub reference_fare_base: f64,
    pub reference_fare_rate: f64,
    pub reference_fare_exponent: f64,
    /// Daily maintenance cost per aircraft as a share of its list price.
    pub daily_maintenance_rate: f64,

    /// Everything about people. See `sim_econ::staff`.
    pub staff: StaffParams,

    /// Gates, the lever against a full airport.
    pub gates: GateParams,

    /// Hangars: maintenance done in-house rather than bought in.
    pub hangars: HangarParams,

    /// Advertising.
    pub marketing: MarketingParams,

    /// The fuel market.
    pub fuel: FuelParams,

    /// The charter market.
    pub charter: CharterParams,

    /// Things the world does to an airline.
    pub incidents: IncidentParams,

    /// Annual interest an airline with no debt pays.
    pub loan_base_rate: f64,
    /// Added to the base rate at full leverage. Borrowing against a fleet that
    /// is already mortgaged costs more, which is what makes taking on debt a
    /// decision rather than free money.
    pub loan_risk_premium: f64,
    /// Repayment term. Aircraft financing runs about twelve years.
    pub loan_term_days: u32,
    /// How much of the fleet's depreciated value a lender will advance.
    pub loan_to_value: f64,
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
    pub competitors: Vec<CompetitorSeed>,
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
        let competitors: Vec<CompetitorSeed> =
            serde_json::from_str(EMBEDDED_COMPETITORS).map_err(|source| ContentError::Parse {
                file: "competitors.json",
                source,
            })?;
        Self::assemble(airports, aircraft_types, economy, competitors)
    }

    pub fn assemble(
        airports: Vec<Airport>,
        aircraft_types: Vec<AircraftType>,
        economy: EconomyParams,
        competitors: Vec<CompetitorSeed>,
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
        let airports: BTreeMap<String, Airport> =
            airports.into_iter().map(|a| (a.code.clone(), a)).collect();
        // A competitor based at an airport that does not exist would silently
        // never fly. Fail the pack instead of shipping a ghost airline.
        for competitor in &competitors {
            if !airports.contains_key(&competitor.base) {
                return Err(ContentError::Invalid(format!(
                    "competitor '{}' is based at unknown airport '{}'",
                    competitor.name, competitor.base
                )));
            }
        }
        Ok(Self {
            airports,
            aircraft_types: aircraft_types
                .into_iter()
                .map(|t| (t.id.clone(), t))
                .collect(),
            economy,
            competitors,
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
        assert!(content.competitors.len() >= 4);
    }

    #[test]
    fn a_competitor_at_an_unknown_airport_is_rejected() {
        let good = Content::embedded().unwrap();
        let airports: Vec<Airport> = good.airports().cloned().collect();
        let types: Vec<AircraftType> = good.aircraft_types().cloned().collect();
        let bad = vec![CompetitorSeed {
            name: "Nowhere Air".into(),
            personality: "LowCost".into(),
            base: "ZZZZ".into(),
            cash: 1.0,
            reputation: 50.0,
        }];
        assert!(matches!(
            Content::assemble(airports, types, good.economy.clone(), bad),
            Err(ContentError::Invalid(_))
        ));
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
