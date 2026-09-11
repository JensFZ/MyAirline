//! The demand and cost model.
//!
//! Demand is built in two steps, the way real traffic forecasting does it:
//! first how many people want to travel between two cities at all, then how
//! those travellers split across the offers available. The split uses a
//! multinomial logit — the standard choice model in transport planning. It has
//! one knob per travel segment (price elasticity), never produces shares
//! outside 0..1, and degrades sensibly when a competitor appears.

use sim_content::{Airport, EconomyParams};

/// The most a low fare can grow a city pair's market. Suppression has no such
/// floor - at a high enough fare nobody flies at all.
pub const MAX_DEMAND_STIMULATION: f64 = 2.0;

/// Travel segments, in the order their shares are read from content.
pub const SEGMENTS: [&str; 4] = ["business", "leisure", "visiting", "tourism"];

/// One airline's offer on a city pair, as the choice model sees it.
#[derive(Debug, Clone, Copy)]
pub struct Offer {
    /// Economy fare in currency units.
    pub price: f64,
    /// Seats offered per day.
    pub seats: u32,
    /// 0..=100.
    pub reputation: f32,
    /// 0..=100. What the airline has bought its way into people's heads with -
    /// see `marketing`. Kept apart from reputation because the two are earned
    /// in completely different ways and decay at completely different speeds.
    pub brand: f32,
    /// Daily departures. Frequency is worth real utility, which is why three
    /// narrow-bodies beat one wide-body offering the same seats.
    pub frequency: u32,
}

/// What a ticket on this route is worth at market rates.
///
/// Everything that reasons about price goes through here: the demand model
/// measures fares against it, and the competitors aim at a multiple of it. One
/// definition, so a change to the curve moves the whole economy together.
pub fn reference_fare(distance_km: f32, params: &EconomyParams) -> f64 {
    params.reference_fare_base
        + params.reference_fare_rate
            * (distance_km.max(50.0) as f64).powf(params.reference_fare_exponent)
}

/// Untapped daily travel demand between two cities, before anyone's offer is
/// taken into account.
pub fn base_daily_demand(
    origin: &Airport,
    destination: &Airport,
    distance_km: f32,
    params: &EconomyParams,
    weekday: u32,
    month: u32,
) -> f64 {
    // Gravity model: traffic grows with the size of both catchments and falls
    // off with distance — steeply at first, where people drive or take the
    // train instead, then more gently.
    let mass = (origin.catchment as f64 * destination.catchment as f64).sqrt();
    let d = distance_km.max(50.0) as f64;
    let distance_term = if d < 400.0 {
        0.35 * (d / 400.0)
    } else {
        (400.0 / d).powf(0.42)
    };

    let weekday_factor = params.weekday_profile[(weekday as usize).min(6)];
    let month_factor = params.month_profile[(month.clamp(1, 12) as usize) - 1];

    // Calibration constant: two ~50 M catchments 800 km apart land near 1500
    // travellers a day, which matches a busy European trunk route.
    const SCALE: f64 = 34.0;
    mass * distance_term * weekday_factor * month_factor * SCALE
}

/// Splits `demand` across `offers` plus an outside option (not flying, or
/// flying with someone not modelled). Returns passengers per offer, capped by
/// the seats each offer actually has.
pub fn allocate_passengers(
    demand: f64,
    offers: &[Offer],
    distance_km: f32,
    params: &EconomyParams,
) -> Vec<u32> {
    if offers.is_empty() || demand <= 0.0 {
        return vec![0; offers.len()];
    }

    let reference_fare = reference_fare(distance_km, params);

    // How many people travel at all, before anyone chooses between offers.
    // Without this the logit saturates: a lone airline doubling its fare kept
    // two thirds of its passengers, an effective elasticity of -0.67, so
    // revenue climbed for as long as the price did.
    let capacity: f64 = offers.iter().map(|offer| offer.seats as f64).sum();
    let market_fare = if capacity <= 0.0 {
        reference_fare
    } else {
        offers
            .iter()
            .map(|offer| offer.price * offer.seats as f64)
            .sum::<f64>()
            / capacity
    };
    // Cheap fares bring people out, but only so many: two cities hold what they
    // hold, and an unbounded response would let a giveaway fare conjure a
    // market that is not there.
    let response = (market_fare / reference_fare)
        .max(0.05)
        .powf(params.market_elasticity)
        .min(MAX_DEMAND_STIMULATION);
    let demand = demand * response;

    let mut captured = vec![0.0f64; offers.len()];

    for segment in SEGMENTS {
        let share = params.segment_share.get(segment).copied().unwrap_or(0.0);
        if share <= 0.0 {
            continue;
        }
        let elasticity = params.elasticity.get(segment).copied().unwrap_or(-1.5);
        let segment_demand = demand * share;

        // The outside option sits at utility 0, so an offer at the reference
        // fare with average reputation captures a little over half a segment.
        let utilities: Vec<f64> = offers
            .iter()
            .map(|offer| {
                let price_term = elasticity * (offer.price.max(1.0) / reference_fare).ln();
                let reputation_term = (offer.reputation as f64 - 50.0) / 55.0;
                let brand_term = marketing::brand_utility(offer.brand, params);
                // Diminishing returns: 1 to 2 daily matters far more than 6 to 7.
                let frequency_term = 0.30 * (offer.frequency.max(1) as f64).ln();
                let business_bonus = if segment == "business" { 0.25 } else { 0.0 };
                price_term + reputation_term + brand_term + frequency_term + business_bonus + 0.55
            })
            .collect();

        let exp_sum: f64 = utilities.iter().map(|u| u.exp()).sum::<f64>() + 1.0;
        for (idx, utility) in utilities.iter().enumerate() {
            captured[idx] += segment_demand * utility.exp() / exp_sum;
        }
    }

    offers
        .iter()
        .zip(captured)
        .map(|(offer, pax)| (pax.round().max(0.0) as u32).min(offer.seats))
        .collect()
}

/// The fuel market.
///
/// Fuel was a constant for the whole of the game so far, which made the
/// largest variable cost an airline has the one thing it never had to think
/// about. A price that moves turns it into a risk, and a risk is something an
/// airline can choose to carry or to lay off.
///
/// The walk is mean-reverting rather than free: fuel has a long-run level it
/// keeps coming back to, and a series without that pull eventually wanders
/// somewhere that is not a fuel shock but a broken economy. The pull is slow
/// on purpose - months, not weeks - because an airline that could simply wait
/// out a spike would never need to hedge.
pub mod fuel {
    use sim_content::FuelParams;

    /// One day of the market. `shock` is a draw in -1..=1.
    pub fn step(spot: f64, shock: f64, params: &FuelParams) -> f64 {
        let pulled = spot + (params.mean_price - spot) * params.reversion;
        let moved = pulled * (1.0 + params.volatility * shock.clamp(-1.0, 1.0));
        clamp(moved, params)
    }

    /// Holds a price inside the band the market is allowed to trade in.
    /// Shared with whatever moves the price from outside - a shock has no more
    /// right to leave the band than a day's drift does.
    pub fn clamp(price: f64, params: &FuelParams) -> f64 {
        price.clamp(
            params.mean_price * params.floor,
            params.mean_price * params.ceiling,
        )
    }

    /// Litres burned flying `distance_km`.
    pub fn litres(distance_km: f32, fuel_per_km: f32) -> f64 {
        (distance_km.max(0.0) * fuel_per_km.max(0.0)) as f64
    }
}

/// Advertising.
///
/// Reputation is what flying with an airline is actually like: it is earned
/// slowly, out of full aircraft and enough ground staff, and it cannot be
/// bought. A brand is the other half - whether anybody thinks of the airline
/// when they book at all - and that is exactly what money buys.
///
/// Three properties keep it a decision rather than a slider that prints
/// passengers:
///
/// * **It decays.** Brand is a stock, not a purchase. Stop paying and it
///   drains back toward what the current budget supports, at the same rate it
///   built up.
/// * **It saturates.** Doubling the budget does not double the brand: spend
///   buys reach, and reach runs out. The curve is `s / (s + h)`, so the first
///   currency unit is worth far more than the thousandth.
/// * **The reach it has to buy grows with the airline.** `h` scales with the
///   seats on sale, because an airline selling ten times as many of them is
///   talking to ten times as many people. Without that, a large airline would
///   get a national brand for the price of a regional one.
///
/// It cannot substitute for being good, only for being known: a full brand is
/// worth about a third of what the span of reputation is worth.
pub mod marketing {
    use sim_content::MarketingParams;

    /// Daily spend that buys half of what money can buy, for an airline of
    /// this size.
    pub fn reach_cost(daily_seats: u32, params: &MarketingParams) -> f64 {
        params.minimum_reach_cost + params.reach_cost_per_seat * daily_seats as f64
    }

    /// The brand a budget sustains, 0..=100. Where the stock ends up if this
    /// is spent every day for long enough.
    pub fn brand_target(daily_spend: f64, daily_seats: u32, params: &MarketingParams) -> f32 {
        let spend = daily_spend.max(0.0);
        if spend <= 0.0 {
            return 0.0;
        }
        let half = reach_cost(daily_seats, params).max(1.0);
        (100.0 * spend / (spend + half)) as f32
    }

    /// One day of movement toward that level. The same rate in both
    /// directions: a brand is as easy to lose as it was to build, which is
    /// what stops a campaign from being a one-off purchase.
    pub fn brand_step(brand: f32, target: f32, params: &MarketingParams) -> f32 {
        (brand + (target - brand) * params.response_rate).clamp(0.0, 100.0)
    }

    /// What that brand is worth in the choice model.
    pub fn brand_utility(brand: f32, params: &super::EconomyParams) -> f64 {
        (brand.clamp(0.0, 100.0) as f64 / 100.0) * params.marketing.max_utility
    }
}

/// What the departure airport charges for the movement itself.
///
/// Weight-based, the way real airport tariffs work: landing and ground
/// handling scale with the aircraft, not with the fact that a flight happened.
/// A flat per-departure charge — what this model used before — makes short
/// routes with small aircraft structurally unprofitable and, worse, makes a
/// 70-seat regional jet pay exactly what a 380-seat wide-body pays.
pub fn movement_fee(mtow_t: f32, fee_per_tonne: f64) -> f64 {
    mtow_t.max(0.0) as f64 * fee_per_tonne
}

/// What an airport charges per passenger handled.
///
/// Real passenger charges are levied on departure. This model draws the
/// passenger count when the flight lands, so the charge is booked then and
/// against the destination — over a round trip both airports collect from both
/// directions, so the airline pays the same either way.
pub fn passenger_fee(passengers: u32, fee_per_passenger: f64) -> f64 {
    passengers as f64 * fee_per_passenger
}

/// Borrowing.
///
/// Aircraft are bought with debt in this industry, and without it a rival that
/// has turned its cash into aircraft simply stops growing however good the next
/// opportunity looks. The rules here are the same for the player and for the
/// competitors.
/// People.
///
/// The cost model had no line that exists independently of flying: fuel, crew
/// block hours, airport charges and aircraft upkeep all stop when the aircraft
/// does. That is why a monopolist on a scarce trunk route earned a 50 %
/// operating margin - there was nothing to earn before profit began.
///
/// Payroll is that line. It is owed every day whether the fleet flies or not,
/// it scales with the fleet and the network rather than with departures, and
/// hiring and firing both cost money, so it cannot be tuned away each morning.
///
/// Everything here is a pure function of the fleet, the network and the
/// content parameters; the world only stores headcounts.
pub mod staff {
    use sim_content::StaffParams;

    /// The four groups an airline employs.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum Role {
        Pilot,
        Cabin,
        Technician,
        Ground,
    }

    impl Role {
        pub const ALL: [Role; 4] = [Role::Pilot, Role::Cabin, Role::Technician, Role::Ground];

        pub fn label(self) -> &'static str {
            match self {
                Role::Pilot => "Pilot",
                Role::Cabin => "Cabin",
                Role::Technician => "Technician",
                Role::Ground => "Ground",
            }
        }

        pub fn from_label(label: &str) -> Option<Role> {
            match label {
                "Pilot" => Some(Role::Pilot),
                "Cabin" => Some(Role::Cabin),
                "Technician" => Some(Role::Technician),
                "Ground" => Some(Role::Ground),
                _ => None,
            }
        }

        pub fn daily_salary(self, params: &StaffParams) -> f64 {
            match self {
                Role::Pilot => params.daily_salary.pilot,
                Role::Cabin => params.daily_salary.cabin,
                Role::Technician => params.daily_salary.technician,
                Role::Ground => params.daily_salary.ground,
            }
        }
    }

    /// How many people one aircraft of `seats` needs, before rounding.
    ///
    /// Fractional on purpose: rounding each aircraft up would make a
    /// ten-aircraft fleet cost noticeably more than ten times one aircraft,
    /// which is the opposite of how a roster works.
    pub fn per_aircraft(seats: u32, params: &StaffParams) -> (f64, f64, f64) {
        let crews = params.crews_per_aircraft;
        let pilots = crews * params.pilots_per_crew;
        let cabin_per_crew = (seats as f64 / params.seats_per_cabin_crew).ceil().max(1.0);
        (
            pilots,
            crews * cabin_per_crew,
            params.technicians_per_aircraft,
        )
    }

    /// The roster a fleet and a network need.
    ///
    /// `seats` is one entry per aircraft owned; `airports` is how many
    /// distinct airports the airline serves.
    pub fn required(seats: &[u32], airports: u32, params: &StaffParams) -> Requirement {
        let mut pilots = 0.0;
        let mut cabin = 0.0;
        let mut technicians = 0.0;
        for &s in seats {
            let (p, c, t) = per_aircraft(s, params);
            pilots += p;
            cabin += c;
            technicians += t;
        }
        Requirement {
            pilots: pilots.ceil() as u32,
            cabin: cabin.ceil() as u32,
            technicians: technicians.ceil() as u32,
            ground: (airports as f64 * params.ground_per_airport).ceil() as u32,
        }
    }

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct Requirement {
        pub pilots: u32,
        pub cabin: u32,
        pub technicians: u32,
        pub ground: u32,
    }

    impl Requirement {
        pub fn of(&self, role: Role) -> u32 {
            match role {
                Role::Pilot => self.pilots,
                Role::Cabin => self.cabin,
                Role::Technician => self.technicians,
                Role::Ground => self.ground,
            }
        }
    }

    /// What a day of this roster costs.
    pub fn daily_payroll(
        pilots: u32,
        cabin: u32,
        technicians: u32,
        ground: u32,
        params: &StaffParams,
    ) -> f64 {
        pilots as f64 * params.daily_salary.pilot
            + cabin as f64 * params.daily_salary.cabin
            + technicians as f64 * params.daily_salary.technician
            + ground as f64 * params.daily_salary.ground
    }

    /// What it costs to bring `count` people of `role` on board.
    pub fn recruitment_cost(role: Role, count: u32, params: &StaffParams) -> f64 {
        count as f64 * role.daily_salary(params) * params.recruitment_days
    }

    /// What it costs to let `count` people of `role` go.
    pub fn severance_cost(role: Role, count: u32, params: &StaffParams) -> f64 {
        count as f64 * role.daily_salary(params) * params.severance_days
    }

    /// How much of an aircraft's wear the technicians on hand prevent.
    ///
    /// A full roster keeps a share of it off; an empty one prevents none. This
    /// is what makes technicians worth their salary rather than a tax.
    pub fn condition_relief(employed: u32, required: u32, params: &StaffParams) -> f32 {
        if required == 0 {
            return params.technician_condition_relief;
        }
        let ratio = (employed as f32 / required as f32).clamp(0.0, 1.0);
        params.technician_condition_relief * ratio
    }
}

pub mod credit {
    use sim_content::EconomyParams;

    /// What a lender will advance against a fleet, net of what is already owed.
    ///
    /// Aircraft are the collateral, so the limit follows their depreciated
    /// value rather than the airline's earnings. An airline with nothing to
    /// pledge can borrow nothing, which is the point.
    pub fn credit_limit(collateral: f64, outstanding: f64, params: &EconomyParams) -> f64 {
        (collateral * params.loan_to_value - outstanding).max(0.0)
    }

    /// The rate offered at a given leverage, 0 being debt-free and 1 fully
    /// mortgaged. Rising with leverage is what stops borrowing from being a
    /// free source of aircraft.
    pub fn offered_rate(leverage: f64, params: &EconomyParams) -> f64 {
        params.loan_base_rate + params.loan_risk_premium * leverage.clamp(0.0, 1.0)
    }

    /// The fixed daily payment that clears `principal` over `term_days` at
    /// `annual_rate` - a standard annuity, so the debt actually retires rather
    /// than sitting there forever.
    pub fn daily_payment(principal: f64, annual_rate: f64, term_days: u32) -> f64 {
        if principal <= 0.0 || term_days == 0 {
            return 0.0;
        }
        let rate = annual_rate / 365.0;
        if rate <= 0.0 {
            return principal / term_days as f64;
        }
        let discount = (1.0 + rate).powi(-(term_days as i32));
        principal * rate / (1.0 - discount)
    }

    /// Splits one day's payment into interest and principal. Interest is a
    /// cost; the principal part is not - it moves debt to equity.
    pub fn split_payment(outstanding: f64, annual_rate: f64, payment: f64) -> (f64, f64) {
        let interest = outstanding * (annual_rate / 365.0);
        // A final payment never repays more than is left owing.
        let principal = (payment - interest).clamp(0.0, outstanding);
        (interest, principal)
    }
}

/// Fuel burn cost for one leg.
pub fn fuel_cost(distance_km: f32, fuel_per_km: f32, price_per_litre: f64) -> f64 {
    distance_km as f64 * fuel_per_km as f64 * price_per_litre
}

/// Crew cost for one leg, scaled by how long the aircraft is in the air.
pub fn crew_cost(distance_km: f32, cruise_kmh: f32, cost_per_block_hour: f64) -> f64 {
    // The constant covers taxi and turn time, which is paid but not flown.
    let block_hours = (distance_km as f64 / cruise_kmh.max(1.0) as f64) + 0.4;
    block_hours * cost_per_block_hour
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_content::Content;

    fn params() -> EconomyParams {
        Content::embedded().unwrap().economy
    }

    fn offer(price: f64) -> Offer {
        Offer {
            price,
            seats: 100_000,
            reputation: 50.0,
            brand: 0.0,
            frequency: 2,
        }
    }

    fn airport(catchment: f32, lat: f32, lon: f32) -> Airport {
        Airport {
            code: "TEST".into(),
            name: "Test".into(),
            city: "Test".into(),
            country: "XX".into(),
            lat,
            lon,
            catchment,
            movement_fee_per_tonne: 20.0,
            passenger_fee: 16.0,
            runway_m: 3500,
            daily_slots: 200,
        }
    }

    /// The regression this formula exists for: the old flat charge billed a
    /// regional jet and a wide-body identically.
    #[test]
    fn a_bigger_aircraft_pays_more_to_use_the_same_airport() {
        let regional = movement_fee(38.0, 20.0);
        let widebody = movement_fee(352.0, 20.0);
        assert!(
            widebody > regional * 5.0,
            "a 352 t aircraft ({widebody}) should pay far more than a 38 t one ({regional})"
        );
    }

    #[test]
    fn fees_scale_linearly_and_never_go_negative() {
        assert_eq!(movement_fee(100.0, 20.0), 2.0 * movement_fee(50.0, 20.0));
        assert_eq!(movement_fee(-5.0, 20.0), 0.0);
        assert_eq!(passenger_fee(0, 16.0), 0.0);
        assert_eq!(passenger_fee(200, 16.0), 3200.0);
    }

    /// The charge per seat is what the flat fee got wrong.
    ///
    /// Under a flat per-departure charge a 70-seat jet paid 5.4 times as much
    /// per seat as a 380-seat wide-body at the same airport, which made small
    /// aircraft unusable for reasons that had nothing to do with the game.
    /// Weight-based charging still costs the wide-body more per seat — heavier
    /// airframes per seat is real — but the penalty is no longer punitive.
    #[test]
    fn the_charge_per_seat_no_longer_punishes_small_aircraft() {
        let per_tonne = 22.0;
        let regional_per_seat = movement_fee(38.0, per_tonne) / 70.0;
        let widebody_per_seat = movement_fee(352.0, per_tonne) / 380.0;

        assert!(
            regional_per_seat < widebody_per_seat,
            "regional {regional_per_seat:.2}/seat should not exceed wide-body {widebody_per_seat:.2}/seat"
        );

        let flat = 4200.0;
        let old_ratio = (flat / 70.0) / (flat / 380.0);
        assert!(
            old_ratio > 5.0,
            "sanity: the old flat charge was {old_ratio:.1}x worse per seat"
        );
    }

    /// A well-loaded short leg at a sensible fare has to earn its keep.
    ///
    /// Note what this does *not* assert: that airport charges are a small
    /// share of cost. On short regional routes they genuinely are the largest
    /// single line — around half here — and pretending otherwise would be
    /// wrong. The model just has to leave room above them.
    #[test]
    fn a_well_loaded_short_leg_covers_its_costs() {
        let params = params();
        let distance = 412.0; // Frankfurt to Hamburg
        let seats = 70;
        let passengers = (seats as f32 * 0.85) as u32;
        let fare = reference_fare(distance, &params) * 1.25;

        let revenue = passengers as f64 * fare;
        let operating = movement_fee(38.0, 22.0)
            + passenger_fee(passengers, 12.0)
            + fuel_cost(distance, 2.4, params.fuel_price_per_litre)
            + crew_cost(distance, 780.0, params.crew_cost_per_block_hour);

        assert!(
            revenue > operating,
            "a well-loaded leg should cover its costs: {revenue:.0} revenue vs {operating:.0} cost"
        );
    }

    #[test]
    fn cheaper_offers_capture_more() {
        let p = params();
        let pax = allocate_passengers(10_000.0, &[offer(80.0), offer(200.0)], 800.0, &p);
        assert!(
            pax[0] > pax[1],
            "cheap {} should beat expensive {}",
            pax[0],
            pax[1]
        );
    }

    #[test]
    fn a_low_fare_stimulates_the_market_within_a_bound() {
        let p = params();
        let offers: Vec<Offer> = (0..8).map(|_| offer(40.0)).collect();
        let total: u32 = allocate_passengers(5_000.0, &offers, 800.0, &p)
            .iter()
            .sum();
        assert!(
            total > 5_000,
            "a fare well under the market should bring people out"
        );
        assert!(
            total as f64 <= 5_000.0 * MAX_DEMAND_STIMULATION,
            "captured {total}, more than the stimulation cap allows"
        );
    }

    /// The response that makes overcharging a mistake: at a high enough fare
    /// most of the market simply does not fly.
    #[test]
    fn a_high_fare_shrinks_the_market() {
        let p = params();
        let reference = reference_fare(800.0, &p);
        let cheap: u32 = allocate_passengers(5_000.0, &[offer(reference)], 800.0, &p)
            .iter()
            .sum();
        let dear: u32 = allocate_passengers(5_000.0, &[offer(reference * 2.0)], 800.0, &p)
            .iter()
            .sum();
        assert!(
            dear * 2 < cheap,
            "doubling the fare should cost more than half the traffic: {dear} vs {cheap}"
        );
    }

    #[test]
    fn seats_cap_the_result() {
        let p = params();
        let tiny = Offer {
            seats: 50,
            ..offer(60.0)
        };
        assert_eq!(allocate_passengers(10_000.0, &[tiny], 800.0, &p)[0], 50);
    }

    #[test]
    fn a_competitor_takes_share_away() {
        let p = params();
        let alone = allocate_passengers(10_000.0, &[offer(120.0)], 800.0, &p)[0];
        let contested = allocate_passengers(10_000.0, &[offer(120.0), offer(120.0)], 800.0, &p)[0];
        assert!(contested < alone, "{contested} should be below {alone}");
    }

    #[test]
    fn a_trunk_route_carries_a_realistic_number_of_people() {
        // Two 50 M-passenger catchments 800 km apart is roughly Frankfurt to
        // Vienna. If this band drifts, every downstream balance number does.
        let demand = base_daily_demand(
            &airport(50.0, 50.0, 8.0),
            &airport(50.0, 48.0, 16.0),
            800.0,
            &params(),
            0,
            5,
        );
        assert!(
            (900.0..2_500.0).contains(&demand),
            "{demand} travellers a day"
        );
    }

    #[test]
    fn the_reference_fare_captures_most_of_the_market() {
        let p = params();
        let distance = 800.0;
        let fare = reference_fare(distance, &p);
        let demand = 1_000.0;
        let pax = allocate_passengers(
            demand,
            &[Offer {
                price: fare,
                seats: u32::MAX,
                reputation: 50.0,
                brand: 0.0,
                frequency: 2,
            }],
            distance,
            &p,
        )[0];
        let share = pax as f64 / demand;
        // A sole operator at the reference fare should be comfortably ahead of
        // "not flying", but never take the whole market.
        assert!(
            (0.55..=0.85).contains(&share),
            "captured {share} of the market"
        );
    }

    #[test]
    fn frequency_beats_a_single_big_flight() {
        let p = params();
        // Seats are deliberately not the constraint here: if both offers fill,
        // the comparison measures the cap rather than the frequency.
        let one_big = Offer {
            price: 120.0,
            seats: u32::MAX,
            reputation: 50.0,
            brand: 0.0,
            frequency: 1,
        };
        let three_small = Offer {
            price: 120.0,
            seats: u32::MAX,
            reputation: 50.0,
            brand: 0.0,
            frequency: 3,
        };
        let a = allocate_passengers(500.0, &[one_big], 800.0, &p)[0];
        let b = allocate_passengers(500.0, &[three_small], 800.0, &p)[0];
        assert!(b > a, "three daily ({b}) should beat one daily ({a})");
    }

    #[test]
    fn demand_falls_with_distance() {
        let p = params();
        let near = base_daily_demand(
            &airport(50.0, 50.0, 8.0),
            &airport(50.0, 48.0, 16.0),
            600.0,
            &p,
            0,
            5,
        );
        let far = base_daily_demand(
            &airport(50.0, 50.0, 8.0),
            &airport(50.0, 48.0, 16.0),
            6000.0,
            &p,
            0,
            5,
        );
        assert!(near > far, "{near} should exceed {far}");
    }
}

#[cfg(test)]
mod credit_tests {
    use super::credit::*;
    use sim_content::Content;

    fn params() -> sim_content::EconomyParams {
        Content::embedded().unwrap().economy
    }

    #[test]
    fn nothing_to_pledge_means_nothing_to_borrow() {
        assert_eq!(credit_limit(0.0, 0.0, &params()), 0.0);
    }

    #[test]
    fn the_limit_follows_the_fleet_and_shrinks_with_debt() {
        let p = params();
        let fleet = 100_000_000.0;
        let fresh = credit_limit(fleet, 0.0, &p);
        assert!(
            fresh > 0.0 && fresh < fleet,
            "advance {fresh} should be a fraction of the fleet"
        );
        assert!(credit_limit(fleet, fresh / 2.0, &p) < fresh);
        // Already borrowed to the limit: no more, and never negative.
        assert_eq!(credit_limit(fleet, fleet, &p), 0.0);
    }

    #[test]
    fn leverage_costs_more() {
        let p = params();
        assert!(offered_rate(0.0, &p) < offered_rate(0.5, &p));
        assert!(offered_rate(0.5, &p) < offered_rate(1.0, &p));
        // Out-of-range leverage must not produce an absurd rate.
        assert_eq!(offered_rate(5.0, &p), offered_rate(1.0, &p));
        assert_eq!(offered_rate(-1.0, &p), offered_rate(0.0, &p));
    }

    /// The whole point of an annuity: paying it every day clears the debt in
    /// the term, and not much later.
    #[test]
    fn the_annuity_retires_the_debt_in_its_term() {
        let principal = 50_000_000.0;
        let rate = 0.07;
        let term = 4380;
        let payment = daily_payment(principal, rate, term);

        let mut outstanding = principal;
        let mut days = 0;
        while outstanding > 0.01 && days < term * 2 {
            let (_, repaid) = split_payment(outstanding, rate, payment);
            outstanding -= repaid;
            days += 1;
        }
        assert!(
            (term as i64 - days as i64).abs() <= 2,
            "cleared in {days} days, expected about {term}"
        );
    }

    #[test]
    fn interest_dominates_early_and_principal_late() {
        let principal = 50_000_000.0;
        let rate = 0.07;
        let payment = daily_payment(principal, rate, 4380);
        let (early_interest, early_principal) = split_payment(principal, rate, payment);
        let (late_interest, late_principal) = split_payment(principal * 0.05, rate, payment);
        assert!(
            early_interest > early_principal,
            "early payments are mostly interest"
        );
        assert!(
            late_principal > late_interest,
            "late payments are mostly principal"
        );
    }

    #[test]
    fn a_final_payment_never_overshoots() {
        let (_, principal) = split_payment(100.0, 0.07, 10_000.0);
        assert_eq!(principal, 100.0, "should repay what is owed and no more");
    }

    #[test]
    fn a_free_loan_still_amortises() {
        assert_eq!(daily_payment(3650.0, 0.0, 365), 10.0);
        assert_eq!(daily_payment(0.0, 0.07, 365), 0.0);
        assert_eq!(daily_payment(1000.0, 0.07, 0), 0.0);
    }
}
