//! Competitor airlines.
//!
//! A leaf crate of pure functions, like `sim-econ` and `sim-ops`: it is handed
//! a description of what an airline currently has and what it could do, and
//! returns decisions. It never touches the world, which is what keeps a
//! competitor's behaviour testable without running a campaign.
//!
//! Rivals are simulated at the route level rather than the aircraft level.
//! They contest the same demand model the player does — the same
//! `allocate_passengers` call, with their offer beside the player's — but
//! their aircraft are capacity, not entities. Flying every rival aircraft
//! minute by minute would cost most of the tick budget to produce numbers
//! nobody ever sees.

use serde::{Deserialize, Serialize};

/// How an AI airline behaves. Each profile weighs the same decisions
/// differently rather than following a different script, so competitors stay
/// readable to the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Personality {
    /// Undercuts on price, flies dense cabins, ignores reputation.
    LowCost,
    /// High fares, high service, defends its hub fiercely.
    Premium,
    /// Dominates one region, rarely expands, hard to dislodge at home.
    RegionalIncumbent,
    /// Opens routes aggressively, often overextends and sometimes fails.
    Expansionist,
}

impl Personality {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "LowCost" => Some(Personality::LowCost),
            "Premium" => Some(Personality::Premium),
            "RegionalIncumbent" => Some(Personality::RegionalIncumbent),
            "Expansionist" => Some(Personality::Expansionist),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Personality::LowCost => "LowCost",
            Personality::Premium => "Premium",
            Personality::RegionalIncumbent => "RegionalIncumbent",
            Personality::Expansionist => "Expansionist",
        }
    }

    /// How much of its fuel burn this airline fixes when it hedges.
    ///
    /// Character again, and the same trade every time: certainty costs a
    /// premium, so the profiles that cannot absorb a bad year buy more of it.
    /// The incumbent hedges most - it has one region and nowhere to run - and
    /// the expansionist least, because it would rather spend the money on
    /// another route.
    pub fn hedge_share(self) -> f64 {
        match self {
            Personality::LowCost => 0.5,
            Personality::Premium => 0.4,
            Personality::RegionalIncumbent => 0.7,
            Personality::Expansionist => 0.2,
        }
    }

    /// The share of turnover this airline spends on advertising.
    ///
    /// Around a point or two of revenue is what airlines really spend, and the
    /// spread across the four is character rather than calibration: the
    /// low-cost carrier buys share with its fares and would rather not pay to
    /// be liked, the premium one is selling exactly that.
    pub fn marketing_share(self) -> f64 {
        match self {
            Personality::LowCost => 0.005,
            Personality::Premium => 0.030,
            Personality::RegionalIncumbent => 0.015,
            Personality::Expansionist => 0.020,
        }
    }

    /// Multiplier applied to the reference fare when this airline prices a
    /// route.
    ///
    /// All four sit inside the band where a route can actually pay for itself.
    /// They used to spread wider, which was harmless while demand barely
    /// responded to price - once it did, the low-cost profiles were structurally
    /// loss-making, and an airline that cannot make money is not a competitor.
    /// The character is in the ordering and in what each one trades away: the
    /// low-cost carrier takes a thin margin and fills its aircraft, the premium
    /// one charges more and flies emptier.
    pub fn price_bias(self) -> f64 {
        match self {
            Personality::LowCost => 0.92,
            Personality::Premium => 1.32,
            Personality::RegionalIncumbent => 1.15,
            Personality::Expansionist => 1.02,
        }
    }

    /// The margin over daily operating cost a route must promise before this
    /// airline will open it.
    ///
    /// Stated as a required return rather than an abstract "appetite" so the
    /// number means something against the scores it is compared with. Routes in
    /// this economy run at roughly 10-40 % over their daily cost once the
    /// airframe is paid for, so a threshold above that band is a refusal to
    /// grow rather than a preference.
    pub fn required_margin(self) -> f64 {
        match self {
            Personality::Expansionist => 0.03,
            Personality::LowCost => 0.10,
            Personality::Premium => 0.18,
            Personality::RegionalIncumbent => 0.25,
        }
    }

    /// How long a route is given to prove itself before it is cut. The
    /// expansionist keeps its mistakes longest, which is how it overextends.
    pub fn patience_days(self) -> u32 {
        match self {
            Personality::LowCost => 21,
            Personality::Premium => 35,
            Personality::RegionalIncumbent => 42,
            Personality::Expansionist => 28,
        }
    }

    /// Extra pull toward routes touching the airline's own base.
    pub fn home_bias(self) -> f64 {
        match self {
            Personality::LowCost => 1.0,
            Personality::Premium => 1.4,
            Personality::RegionalIncumbent => 2.6,
            Personality::Expansionist => 1.1,
        }
    }
}

/// How one of the airline's routes has been doing.
#[derive(Debug, Clone, Copy)]
pub struct RouteReport {
    /// Index into the airline's own route list.
    pub index: usize,
    pub distance_km: f32,
    pub price: f64,
    pub load_factor: f32,
    /// Operating result over the review window, in currency units.
    pub profit: f64,
    /// How long the route has been open.
    pub age_days: u32,
    /// Whether the route starts or ends at the airline's base.
    pub touches_base: bool,
    /// What this route would score if it were being considered today, on the
    /// same scale `opportunity_score` puts candidates on. Comparing a held
    /// route with a candidate is only meaningful if both are measured the same
    /// way.
    pub score: f64,
}

/// A city pair the airline does not serve yet.
#[derive(Debug, Clone, Copy)]
pub struct MarketOption {
    /// Index into the candidate list the caller supplied.
    pub index: usize,
    pub distance_km: f32,
    /// Travellers a day on the pair, before anyone's offer.
    pub demand: f64,
    /// How many airlines already fly it, the player included.
    pub incumbents: u32,
    /// The fare the airlines already there are charging, if any. A fat one is
    /// not a deterrent - it is the clearest invitation to enter there is.
    pub incumbent_price: Option<f64>,
    pub touches_base: bool,
    /// What one day of capacity on this route would cost to operate.
    pub daily_cost: f64,
    /// What it costs to put the route into service — the aircraft the route
    /// actually needs, which is not the cheapest aircraft in the catalogue.
    pub capex: f64,
    /// Seats one day of the intended service would offer.
    pub daily_seats: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Decision {
    /// Close the route at this index.
    Close { route: usize },
    /// Move the route's fare to this value.
    Reprice { route: usize, price: f64 },
    /// Open the candidate at this index.
    Open { option: usize },
}

/// What the airline is willing to consider this review.
#[derive(Debug, Clone, Copy)]
pub struct Situation {
    pub personality: Personality,
    pub cash: f64,
    /// Cash the airline keeps back rather than spending on expansion.
    pub reserve: f64,
    /// What it could still borrow against its fleet. Aircraft are bought with
    /// debt in this industry; an airline held to its cash balance stops growing
    /// the moment it has spent it, however good the next route looks.
    pub borrowable: f64,
    /// Routes it may hold at most, so a runaway expansionist still terminates.
    pub max_routes: usize,
    pub route_count: usize,
}

/// How much better a candidate must score than the weakest route already held
/// before a full airline trades one for the other. Without the margin a full
/// network would churn on every review.
const SWAP_ADVANTAGE: f64 = 1.25;

/// The fare this personality wants on a route, given how full it is running.
///
/// The load-factor nudge is what makes rivals responsive: an airline running
/// full is leaving money on the table and raises, one flying empty cuts. It is
/// bounded so a price war cannot spiral to zero.
pub fn target_price(personality: Personality, reference_fare: f64, load_factor: f32) -> f64 {
    let base = reference_fare * personality.price_bias();
    // A route running full is under-priced, and timidly so at 6 %: an airline
    // that never discovers what its full aircraft are worth cannot fund the
    // next one, which is how rivals shrink out of the market while a player
    // charging well above the reference fare fills every seat.
    let nudge = match load_factor {
        l if l > 0.92 => 1.18,
        l if l > 0.80 => 1.06,
        l if l < 0.45 => 0.88,
        l if l < 0.62 => 0.96,
        _ => 1.0,
    };
    (base * nudge).clamp(reference_fare * 0.45, reference_fare * 2.0)
}

/// Decides what an airline does at a review.
///
/// Returns at most one opening per review on purpose: an airline that could
/// open its whole network in one day would make the market lurch rather than
/// develop, and the player would never see it coming.
pub fn decide(
    situation: Situation,
    routes: &[RouteReport],
    options: &[MarketOption],
    reference_fare: &dyn Fn(f32) -> f64,
) -> Vec<Decision> {
    let mut decisions = Vec::new();
    let personality = situation.personality;

    // 1. Cut routes that have had their chance and are still losing money.
    for route in routes {
        if route.age_days >= personality.patience_days() && route.profit < 0.0 {
            decisions.push(Decision::Close { route: route.index });
        }
    }

    // 2. Reprice everything that survives, toward the personality's target.
    let closing: Vec<usize> = decisions
        .iter()
        .filter_map(|d| match d {
            Decision::Close { route } => Some(*route),
            _ => None,
        })
        .collect();
    for route in routes {
        if closing.contains(&route.index) {
            continue;
        }
        let want = target_price(
            personality,
            reference_fare(route.distance_km),
            route.load_factor,
        );
        // Move part of the way, so fares drift rather than jump and the player
        // has a chance to react.
        let next = route.price + (want - route.price) * 0.34;
        if (next - route.price).abs() > route.price * 0.01 {
            decisions.push(Decision::Reprice {
                route: route.index,
                price: next,
            });
        }
    }

    // 3. Consider one opening. An airline at its cap can still take a clearly
    //    better route by dropping its weakest - otherwise networks freeze the
    //    moment they fill up, and a market that has stopped moving is not
    //    competition.
    let closing_already = !closing.is_empty();
    let room = situation.route_count < situation.max_routes || closing_already;
    {
        let spendable = situation.cash - situation.reserve + situation.borrowable;
        let mut best: Option<(f64, usize)> = None;
        for option in options {
            // Affordability is per option: the aircraft a long route needs can
            // cost five times what a short one needs, and checking against the
            // catalogue's cheapest type is how an airline buys a wide-body it
            // cannot pay for.
            if option.capex > spendable {
                continue;
            }
            let score = opportunity_score(personality, option, reference_fare(option.distance_km));
            if score > 0.0 && best.map_or(true, |(current, _)| score > current) {
                best = Some((score, option.index));
            }
        }
        if let Some((score, option)) = best {
            if score < personality.required_margin() {
                return decisions;
            }
            if room {
                decisions.push(Decision::Open { option });
            } else if let Some(weakest) = weakest_held(routes, &closing) {
                // A full airline trades up when the newcomer is clearly better
                // than the weakest thing it holds. Both sides are scored the
                // same way, so the comparison means something - and the margin
                // stops an airline churning its network every review.
                if score < weakest.score * SWAP_ADVANTAGE {
                    return decisions;
                }
                decisions.push(Decision::Close {
                    route: weakest.index,
                });
                decisions.retain(
                    |d| !matches!(d, Decision::Reprice { route, .. } if *route == weakest.index),
                );
                decisions.push(Decision::Open { option });
            }
        }
    }

    decisions
}

/// The weakest route still held, by the same measure candidates are judged by.
fn weakest_held<'a>(routes: &'a [RouteReport], closing: &[usize]) -> Option<&'a RouteReport> {
    routes
        .iter()
        .filter(|route| !closing.contains(&route.index))
        .min_by(|a, b| a.score.total_cmp(&b.score))
}

/// How attractive an unserved city pair looks, roughly normalised so 1.0 is a
/// clearly good route and 0 is not worth flying.
pub fn opportunity_score(
    personality: Personality,
    option: &MarketOption,
    reference_fare: f64,
) -> f64 {
    if option.daily_seats == 0 || option.daily_cost <= 0.0 {
        return 0.0;
    }
    // Rivals hurt twice, and both need to be here. They take passengers, and
    // they push the achievable fare down. Modelling only the first lets a
    // crowded pair look as good as an empty one whenever demand is high enough
    // to fill the aircraft either way - which is exactly when a price war is
    // most likely.
    let share = 1.0 / (1.0 + option.incumbents as f64 * 0.8);
    let fare_pressure = 1.0 / (1.0 + option.incumbents as f64 * 0.1);
    // Charging above the market costs share. Without this the premium profiles
    // score every route higher than everyone else simply for intending to
    // charge more, which is the opposite of what the demand model does to them.
    let own_price_share = personality.price_bias().powf(-1.2);
    // An incumbent charging well above the market is pricing travellers out,
    // and those travellers are exactly what a new entrant picks up. It also
    // sets the fare an entrant can ask for without being the expensive one.
    let overpricing = option
        .incumbent_price
        .map_or(1.0, |charged| (charged / reference_fare).clamp(0.5, 3.0));
    let expected_passengers = (option.demand * share * own_price_share * overpricing.powf(0.9))
        .min(option.daily_seats as f64);
    let fare = reference_fare * personality.price_bias() * fare_pressure * overpricing.powf(0.5);
    let margin = expected_passengers * fare - option.daily_cost;

    // Charge the aircraft against the route over an airframe working life, so
    // a thin route cannot justify an expensive one just because its daily
    // operating margin happens to be positive.
    const PAYBACK_DAYS: f64 = 7300.0;
    let daily_capex = option.capex / PAYBACK_DAYS;
    let normalised = (margin - daily_capex) / (option.daily_cost + daily_capex);
    let home = if option.touches_base {
        personality.home_bias()
    } else {
        1.0
    };
    (normalised * home).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reference(distance_km: f32) -> f64 {
        118.0 * (distance_km as f64 / 1000.0).max(0.15)
    }

    fn situation(personality: Personality, route_count: usize) -> Situation {
        Situation {
            personality,
            cash: 100_000_000.0,
            reserve: 10_000_000.0,
            borrowable: 0.0,
            max_routes: 12,
            route_count,
        }
    }

    fn route(index: usize, profit: f64, age_days: u32, load_factor: f32) -> RouteReport {
        RouteReport {
            index,
            distance_km: 800.0,
            price: 100.0,
            load_factor,
            profit,
            age_days,
            touches_base: true,
            score: 0.5,
        }
    }

    fn option(index: usize, demand: f64, incumbents: u32) -> MarketOption {
        MarketOption {
            index,
            distance_km: 800.0,
            demand,
            incumbents,
            incumbent_price: None,
            touches_base: true,
            daily_cost: 26_000.0,
            capex: 52_000_000.0,
            daily_seats: 600,
        }
    }

    #[test]
    fn profiles_are_distinguishable() {
        assert!(Personality::LowCost.price_bias() < Personality::Premium.price_bias());
        assert!(
            Personality::Expansionist.required_margin()
                < Personality::RegionalIncumbent.required_margin()
        );
        assert!(Personality::RegionalIncumbent.home_bias() > Personality::LowCost.home_bias());
    }

    #[test]
    fn personality_names_round_trip() {
        for personality in [
            Personality::LowCost,
            Personality::Premium,
            Personality::RegionalIncumbent,
            Personality::Expansionist,
        ] {
            assert_eq!(Personality::parse(personality.label()), Some(personality));
        }
        assert_eq!(Personality::parse("Nonsense"), None);
    }

    #[test]
    fn a_full_route_gets_more_expensive_and_an_empty_one_cheaper() {
        let full = target_price(Personality::LowCost, 100.0, 0.97);
        let neutral = target_price(Personality::LowCost, 100.0, 0.70);
        let empty = target_price(Personality::LowCost, 100.0, 0.30);
        assert!(full > neutral, "{full} should exceed {neutral}");
        assert!(empty < neutral, "{empty} should undercut {neutral}");
    }

    /// A price war has to bottom out, or two low-cost rivals would drive the
    /// fare to zero and the demand model with it.
    #[test]
    fn prices_stay_inside_a_band() {
        for load in [0.0, 0.3, 0.5, 0.7, 0.9, 1.0] {
            for personality in [Personality::LowCost, Personality::Premium] {
                let price = target_price(personality, 100.0, load);
                assert!((45.0..=200.0).contains(&price), "{price} out of band");
            }
        }
    }

    #[test]
    fn a_losing_route_is_cut_once_patience_runs_out() {
        let personality = Personality::LowCost;
        let young = decide(
            situation(personality, 3),
            &[route(0, -50_000.0, 5, 0.4)],
            &[],
            &reference,
        );
        assert!(
            !young.contains(&Decision::Close { route: 0 }),
            "a five-day-old route should get more time"
        );

        let old = decide(
            situation(personality, 3),
            &[route(0, -50_000.0, personality.patience_days() + 1, 0.4)],
            &[],
            &reference,
        );
        assert!(old.contains(&Decision::Close { route: 0 }));
    }

    #[test]
    fn a_profitable_route_is_never_cut() {
        let decisions = decide(
            situation(Personality::LowCost, 3),
            &[route(0, 90_000.0, 400, 0.9)],
            &[],
            &reference,
        );
        assert!(!decisions
            .iter()
            .any(|d| matches!(d, Decision::Close { .. })));
    }

    #[test]
    fn a_closing_route_is_not_also_repriced() {
        let personality = Personality::LowCost;
        let decisions = decide(
            situation(personality, 3),
            &[route(0, -50_000.0, personality.patience_days() + 1, 0.2)],
            &[],
            &reference,
        );
        assert!(!decisions
            .iter()
            .any(|d| matches!(d, Decision::Reprice { route: 0, .. })));
    }

    #[test]
    fn at_most_one_route_opens_per_review() {
        let options: Vec<MarketOption> = (0..6).map(|i| option(i, 4000.0, 0)).collect();
        let decisions = decide(
            situation(Personality::Expansionist, 1),
            &[],
            &options,
            &reference,
        );
        assert_eq!(
            decisions
                .iter()
                .filter(|d| matches!(d, Decision::Open { .. }))
                .count(),
            1
        );
    }

    /// Away from home, on a pair five rivals already fly: worth taking for an
    /// airline that expands on thin margins, not for one that does not.
    #[test]
    fn appetite_decides_whether_a_thin_route_is_taken() {
        let mut away = option(0, 1200.0, 2);
        away.touches_base = false;
        let thin = vec![away];
        let bold = decide(
            situation(Personality::Expansionist, 1),
            &[],
            &thin,
            &reference,
        );
        let cautious = decide(
            situation(Personality::RegionalIncumbent, 1),
            &[],
            &thin,
            &reference,
        );
        assert!(
            bold.iter().any(|d| matches!(d, Decision::Open { .. })),
            "the expansionist should take it"
        );
        assert!(
            !cautious.iter().any(|d| matches!(d, Decision::Open { .. })),
            "the incumbent should not"
        );
    }

    #[test]
    fn expansion_stops_at_the_route_cap_and_at_the_reserve() {
        let options = vec![option(0, 8000.0, 0)];
        let full = Situation {
            route_count: 12,
            ..situation(Personality::Expansionist, 12)
        };
        assert!(!decide(full, &[], &options, &reference)
            .iter()
            .any(|d| matches!(d, Decision::Open { .. })));

        let broke = Situation {
            cash: 11_000_000.0,
            ..situation(Personality::Expansionist, 1)
        };
        assert!(!decide(broke, &[], &options, &reference)
            .iter()
            .any(|d| matches!(d, Decision::Open { .. })));
    }

    /// The regression that bankrupted every rival in the first campaign: they
    /// were cleared to expand against the cheapest aircraft in the catalogue,
    /// then bought the one the route actually needed.
    #[test]
    fn an_option_the_airline_cannot_pay_for_is_never_chosen() {
        let cheap = MarketOption {
            index: 0,
            capex: 28_000_000.0,
            ..option(0, 8000.0, 0)
        };
        let dear = MarketOption {
            index: 1,
            capex: 148_000_000.0,
            distance_km: 9000.0,
            demand: 40_000.0,
            ..option(1, 40_000.0, 0)
        };
        let decisions = decide(
            situation(Personality::Expansionist, 1),
            &[],
            &[cheap, dear],
            &reference,
        );
        assert_eq!(
            decisions
                .iter()
                .filter_map(|d| match d {
                    Decision::Open { option } => Some(*option),
                    _ => None,
                })
                .collect::<Vec<_>>(),
            vec![0],
            "should take the affordable route, not the far more attractive one it cannot buy"
        );
    }

    /// A cheap route and an expensive one with the same daily margin are not
    /// equally good: the aircraft has to pay for itself too.
    #[test]
    fn capex_is_charged_against_the_opportunity() {
        let cheap = MarketOption {
            capex: 28_000_000.0,
            ..option(0, 3000.0, 0)
        };
        let dear = MarketOption {
            capex: 148_000_000.0,
            ..option(0, 3000.0, 0)
        };
        let personality = Personality::LowCost;
        assert!(
            opportunity_score(personality, &cheap, reference(800.0))
                > opportunity_score(personality, &dear, reference(800.0))
        );
    }

    #[test]
    fn a_crowded_pair_scores_below_an_empty_one() {
        let empty = opportunity_score(
            Personality::LowCost,
            &option(0, 3000.0, 0),
            reference(800.0),
        );
        let crowded = opportunity_score(
            Personality::LowCost,
            &option(0, 3000.0, 5),
            reference(800.0),
        );
        assert!(empty > crowded, "{empty} should beat {crowded}");
    }

    #[test]
    fn the_incumbent_prefers_its_own_doorstep() {
        let mut away = option(0, 3000.0, 1);
        away.touches_base = false;
        let home = option(0, 3000.0, 1);
        let personality = Personality::RegionalIncumbent;
        assert!(
            opportunity_score(personality, &home, reference(800.0))
                > opportunity_score(personality, &away, reference(800.0))
        );
    }
}

#[cfg(test)]
mod swap_tests {
    use super::*;

    fn reference(distance_km: f32) -> f64 {
        118.0 * (distance_km as f64 / 1000.0).max(0.15)
    }

    fn full_airline(personality: Personality) -> Situation {
        Situation {
            personality,
            cash: 100_000_000.0,
            reserve: 10_000_000.0,
            borrowable: 0.0,
            max_routes: 3,
            route_count: 3,
        }
    }

    fn held(index: usize, profit: f64) -> RouteReport {
        RouteReport {
            index,
            distance_km: 800.0,
            price: 100.0,
            load_factor: 0.7,
            profit,
            age_days: 5,
            touches_base: true,
            score: if profit > 0.0 { 0.9 } else { 0.0 },
        }
    }

    fn candidate() -> MarketOption {
        MarketOption {
            index: 0,
            distance_km: 800.0,
            demand: 4000.0,
            incumbents: 0,
            incumbent_price: None,
            touches_base: true,
            daily_cost: 26_000.0,
            capex: 52_000_000.0,
            daily_seats: 600,
        }
    }

    /// A full airline whose routes are all earning stays as it is. Otherwise
    /// networks would churn every review for no reason.
    #[test]
    fn a_full_airline_with_healthy_routes_does_not_churn() {
        let routes = [held(0, 40_000.0), held(1, 30_000.0), held(2, 20_000.0)];
        let decisions = decide(
            full_airline(Personality::Expansionist),
            &routes,
            &[candidate()],
            &reference,
        );
        assert!(!decisions.iter().any(|d| matches!(d, Decision::Open { .. })));
        assert!(!decisions
            .iter()
            .any(|d| matches!(d, Decision::Close { .. })));
    }

    /// A full airline carrying a loss-maker trades it for something better.
    #[test]
    fn a_full_airline_trades_out_its_loss_maker() {
        let routes = [held(0, 40_000.0), held(1, -12_000.0), held(2, 20_000.0)];
        let decisions = decide(
            full_airline(Personality::Expansionist),
            &routes,
            &[candidate()],
            &reference,
        );
        assert!(decisions.contains(&Decision::Close { route: 1 }));
        assert!(decisions.contains(&Decision::Open { option: 0 }));
        // The route being dropped must not also be repriced.
        assert!(!decisions
            .iter()
            .any(|d| matches!(d, Decision::Reprice { route: 1, .. })));
    }

    /// An over-priced incumbent is an invitation, not a deterrent.
    #[test]
    fn a_pair_where_the_incumbent_overcharges_scores_higher() {
        let fair = MarketOption {
            incumbents: 1,
            incumbent_price: Some(reference(800.0)),
            ..candidate()
        };
        let fat = MarketOption {
            incumbents: 1,
            incumbent_price: Some(reference(800.0) * 1.6),
            ..candidate()
        };
        let personality = Personality::LowCost;
        assert!(
            opportunity_score(personality, &fat, reference(800.0))
                > opportunity_score(personality, &fair, reference(800.0)),
            "a fat incumbent fare should attract entry"
        );
    }
}

#[cfg(test)]
mod credit_tests {
    use super::*;

    fn reference(distance_km: f32) -> f64 {
        118.0 * (distance_km as f64 / 1000.0).max(0.15)
    }

    fn option() -> MarketOption {
        MarketOption {
            index: 0,
            distance_km: 800.0,
            demand: 4000.0,
            incumbents: 0,
            incumbent_price: None,
            touches_base: true,
            daily_cost: 26_000.0,
            capex: 52_000_000.0,
            daily_seats: 600,
        }
    }

    fn out_of_cash(borrowable: f64) -> Situation {
        Situation {
            personality: Personality::Expansionist,
            cash: 12_000_000.0,
            reserve: 8_000_000.0,
            borrowable,
            max_routes: 12,
            route_count: 2,
        }
    }

    /// The state every rival was ending up in: asset-rich, cash-poor, and
    /// therefore frozen however good the next route looked.
    #[test]
    fn without_credit_a_cash_poor_airline_cannot_expand() {
        let decisions = decide(out_of_cash(0.0), &[], &[option()], &reference);
        assert!(!decisions.iter().any(|d| matches!(d, Decision::Open { .. })));
    }

    #[test]
    fn credit_lets_it_buy_the_aircraft_the_route_needs() {
        let decisions = decide(out_of_cash(60_000_000.0), &[], &[option()], &reference);
        assert!(decisions.contains(&Decision::Open { option: 0 }));
    }

    #[test]
    fn credit_that_still_falls_short_changes_nothing() {
        let decisions = decide(out_of_cash(20_000_000.0), &[], &[option()], &reference);
        assert!(!decisions.iter().any(|d| matches!(d, Decision::Open { .. })));
    }
}
