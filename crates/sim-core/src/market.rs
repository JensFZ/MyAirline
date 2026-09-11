//! The daily market: who gets which passengers, and how the rivals fare.
//!
//! This is where competition actually happens. Every airline's offer on a city
//! pair — the player's route and every rival's — goes into one
//! `allocate_passengers` call, so a competitor taking share is the same
//! mechanism as the player losing it, not a separate penalty applied
//! afterwards.
//!
//! Rivals are settled at the route level, once a day. They pay the same fuel,
//! crew and airport charges the player does, computed with the same functions;
//! what they skip is flying each aircraft minute by minute, which would cost
//! most of the tick budget to produce numbers nobody sees.

use crate::ids::{AirportId, RouteId};
use crate::money::Money;
use crate::world::{AiRoute, Competitor, World};
use sim_ai::{Decision, MarketOption, Personality, RouteReport, Situation};
use sim_content::{distance_km, Content};
use sim_econ::Offer;

/// Days between an AI airline's strategy reviews. Rivals are staggered across
/// the week by index, so the market shifts continuously instead of lurching
/// every seventh day.
pub const REVIEW_INTERVAL_DAYS: u32 = 7;

/// The most routes any rival will hold. Without a cap the expansionist grows
/// until the candidate list runs out, which is not a strategy.
const MAX_AI_ROUTES: usize = 20;

/// Airports a rival will open routes from: its base plus the busiest few it
/// already serves. Capped because every extra origin multiplies the candidate
/// list, and an airline with a dozen hubs is not a strategy either.
const MAX_ORIGINS: usize = 4;

/// How cheap fuel has to look before a rival fixes its price. Below the
/// long-run mean and no higher: certainty bought at the top of the market is
/// the expensive kind.
const HEDGE_TRIGGER: f64 = 0.95;

/// How long a rival fixes it for. Half a year - long enough to matter, short
/// enough that a rival is not still paying last decade's price.
const HEDGE_DAYS: u32 = 180;

/// Cash a rival keeps back rather than spending on another route.
const CASH_RESERVE: f64 = 8_000_000.0;

/// How full an airport has to be before an airline will pay to reserve room at
/// it.
///
/// Half, which is not scarcity - and that is the point. It is the last moment
/// at which a whole holding can still be bought: an airline that waits for the
/// apron to be genuinely tight finds there is nothing left to reserve, because
/// what it wants to hold is exactly what everybody else has just taken. Tried
/// at 0.85 first, where the rule did not fire once in ten years.
const GATE_PRESSURE: f64 = 0.5;

/// The most of its takings an airline will commit to standing rent.
///
/// Without it the rule is affordable-today and ruinous-thereafter: a lease is
/// permanent, and the small regionals - the ones that make a market contested
/// in the first place - would sign away a fifth of their turnover for room
/// they had no traffic to fill. Baltic Wings went bankrupt twice over before
/// this line existed.
const GATE_SHARE_OF_REVENUE: f64 = 0.05;

/// The share of its own movements an airline must have at an airport before it
/// will pay to hold room there.
///
/// Reserving a spoke is the waste the first rule fell into: an airline that
/// flies somewhere twice a day protects nothing worth the rent, and can move
/// the service instead. A hub it cannot move is the only thing worth
/// defending.
const GATE_HUB_SHARE: f64 = 0.25;

/// Fraction of an aircraft's price recovered when a rival drops a route.
const CLOSURE_RECOVERY: f64 = 0.6;

/// City pairs with everyone offering on them, built once per allocation.
type PairOffers = Vec<((AirportId, AirportId), Vec<(OfferOwner, Offer)>)>;

/// Who an offer on a city pair belongs to.
#[derive(Debug, Clone, Copy)]
enum OfferOwner {
    Player(RouteId),
    Ai { airline: usize, route: usize },
}

/// What one aircraft's own people cost per day.
///
/// The candidate ranking and the held-route score both need it, and they have
/// to use the same number: scoring what an airline holds against a different
/// cost basis than what it might open is how the network trading rule went
/// wrong the first time.
///
/// Ground staff are deliberately left out. They are shared across everything
/// the airline flies from an airport and are mostly already paid at the base,
/// so charging a full set to each route would overstate what one more route
/// actually costs.
fn crew_payroll(seats: u32, content: &Content) -> f64 {
    let params = &content.economy.staff;
    let (pilots, cabin, technicians) = sim_econ::staff::per_aircraft(seats, params);
    pilots * params.daily_salary.pilot
        + cabin * params.daily_salary.cabin
        + technicians * params.daily_salary.technician
}

/// A city pair key that does not care about direction: a route EDDF-EDDH and
/// one EDDH-EDDF compete for the same travellers.
fn pair_key(a: AirportId, b: AirportId) -> (AirportId, AirportId) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Runs the allocation and writes each route's share back.
///
/// Safe to call in the middle of a day, and it has to be: assigning an
/// aircraft or changing a fare rearranges who is offering what, and the market
/// has to be recomputed against every rival rather than against the player's
/// own route alone. Legs already flown and passengers already carried are
/// subtracted, so a recompute never hands a route a second full-day allowance.
pub fn allocate_day(world: &mut World, content: &Content) {
    let date = world.date();
    let mut pairs: PairOffers = Vec::new();

    let mut push = |key: (AirportId, AirportId), entry: (OfferOwner, Offer)| {
        if let Some(slot) = pairs.iter_mut().find(|(existing, _)| *existing == key) {
            slot.1.push(entry);
        } else {
            pairs.push((key, vec![entry]));
        }
    };

    // --- the player's routes ---
    for (id, route) in world.routes.iter() {
        if !route.active {
            continue;
        }
        let assigned: Vec<u32> = world
            .aircraft
            .iter()
            .filter(|(_, ac)| ac.route == Some(id))
            .map(|(_, ac)| ac.seats)
            .collect();
        if assigned.is_empty() {
            continue;
        }
        let seats = assigned.iter().sum::<u32>() * route.daily_frequency * 2;
        push(
            pair_key(route.origin, route.destination),
            (
                OfferOwner::Player(id),
                Offer {
                    price: route.price.units(),
                    seats,
                    reputation: world.airline.reputation,
                    brand: world.airline.brand,
                    frequency: route.daily_frequency * assigned.len() as u32,
                },
            ),
        );
    }

    // --- the rivals' routes ---
    for (airline_index, airline) in world.competitors.iter().enumerate() {
        if airline.bankrupt {
            continue;
        }
        for (route_index, route) in airline.routes.iter().enumerate() {
            push(
                pair_key(route.origin, route.destination),
                (
                    OfferOwner::Ai {
                        airline: airline_index,
                        route: route_index,
                    },
                    Offer {
                        price: route.price.units(),
                        seats: route.daily_seats(),
                        reputation: airline.reputation,
                        brand: airline.brand,
                        frequency: route.daily_frequency,
                    },
                ),
            );
        }
    }

    // --- allocate each pair once, across everyone on it ---
    let mut player_share: Vec<(RouteId, u32)> = Vec::new();
    let mut ai_share: Vec<((usize, usize), u32)> = Vec::new();

    for (key, entries) in &pairs {
        let (Some(from), Some(to)) = (
            content.airport(key.0.as_str()),
            content.airport(key.1.as_str()),
        ) else {
            continue;
        };
        let distance = distance_km(from, to);
        let demand = sim_econ::base_daily_demand(
            from,
            to,
            distance,
            &content.economy,
            date.weekday(),
            date.month,
        ) * crate::incidents::demand_factor(world, key.0, key.1);
        let offers: Vec<Offer> = entries.iter().map(|(_, offer)| *offer).collect();
        let allocation = sim_econ::allocate_passengers(demand, &offers, distance, &content.economy);

        for ((owner, _), pax) in entries.iter().zip(allocation) {
            match owner {
                OfferOwner::Player(id) => player_share.push((*id, pax)),
                OfferOwner::Ai { airline, route } => ai_share.push(((*airline, *route), pax)),
            }
        }
    }

    // --- write back ---
    // Routes that got no allocation this pass are idle today: no aircraft, or
    // closed. Clear them before applying the shares.
    for (_, route) in world.routes.iter_mut() {
        route.departures_planned_today = route.flights_today;
        route.pax_pool = 0;
    }
    for (id, pax) in player_share {
        let assigned = world
            .aircraft
            .iter()
            .filter(|(_, ac)| ac.route == Some(id))
            .count() as u32;
        let route = &mut world.routes[id];
        let planned = route.daily_frequency * 2 * assigned;
        route.departures_planned_today = planned.max(route.flights_today);
        route.pax_pool = pax.saturating_sub(route.pax_carried_today);
    }
    for ((airline, route), pax) in ai_share {
        world.competitors[airline].routes[route].pax_today = pax;
    }
}

/// One candidate as the review sees it, with the score it would be judged by.
/// For diagnostics and calibration only - the game itself never calls this.
#[doc(hidden)]
pub struct Candidate {
    pub option: MarketOption,
    pub plan: RoutePlan,
    pub score: f64,
}

/// Every option a rival could take right now, scored. Lets the test bench show
/// where the ranking actually sits instead of leaving it to be guessed at.
#[doc(hidden)]
pub fn candidate_report(world: &World, content: &Content, index: usize) -> Vec<Candidate> {
    let personality = world.competitors[index].personality;
    let (options, plans) = market_options(world, content, index);
    options
        .into_iter()
        .zip(plans)
        .map(|(option, plan)| {
            let score = sim_ai::opportunity_score(
                personality,
                &option,
                sim_econ::reference_fare(option.distance_km, &content.economy),
            );
            Candidate {
                option,
                plan,
                score,
            }
        })
        .collect()
}

/// Books a rival's day: what it carried, earned and spent.
pub fn settle_competitors(world: &mut World, content: &Content) {
    let spot = world.fuel.spot;
    for airline in world.competitors.iter_mut() {
        if airline.bankrupt {
            continue;
        }
        let mut passengers = 0;
        let mut revenue = Money::ZERO;
        let mut costs = Money::ZERO;

        // What fuel costs this airline today. Worked out before the routes are
        // priced rather than inside the loop, because a hedge covers a share
        // of the whole day's burn and not a share of every leg: with the
        // litres known, the effective price is one number, and the take-or-pay
        // on anything it contracted and did not burn falls out of the same
        // arithmetic.
        let burn: f64 = airline
            .routes
            .iter()
            .filter_map(|route| {
                let aircraft_type = content.aircraft_type(&route.type_id)?;
                Some(
                    sim_econ::fuel::litres(route.distance_km, aircraft_type.fuel_per_km)
                        * (route.daily_frequency * 2) as f64,
                )
            })
            .sum();
        let fuel_price = match &airline.fuel_hedge {
            Some(hedge) => {
                let covered = hedge.litres_per_day.min(burn);
                let wasted = (hedge.litres_per_day - burn).max(0.0);
                costs += Money::from_f64(wasted * hedge.price_per_litre);
                if burn <= 0.0 {
                    spot
                } else {
                    (covered * hedge.price_per_litre + (burn - covered) * spot) / burn
                }
            }
            None => spot,
        };

        for route in airline.routes.iter_mut() {
            let pax = route.pax_today.min(route.daily_seats());
            let flights = route.daily_frequency * 2;
            let leg_pax = if flights == 0 { 0 } else { pax / flights };

            let Some(aircraft_type) = content.aircraft_type(&route.type_id) else {
                continue;
            };
            let (Some(from), Some(to)) = (
                content.airport(route.origin.as_str()),
                content.airport(route.destination.as_str()),
            ) else {
                continue;
            };

            // The same cost functions the player's flights use, applied once
            // per leg rather than once per simulated departure.
            let per_leg =
                sim_econ::fuel_cost(route.distance_km, aircraft_type.fuel_per_km, fuel_price)
                    + sim_econ::crew_cost(
                        route.distance_km,
                        aircraft_type.cruise_kmh,
                        content.economy.crew_cost_per_block_hour,
                    );
            let outbound_fee =
                sim_econ::movement_fee(aircraft_type.mtow_t, from.movement_fee_per_tonne)
                    + sim_econ::passenger_fee(leg_pax, to.passenger_fee);
            let inbound_fee =
                sim_econ::movement_fee(aircraft_type.mtow_t, to.movement_fee_per_tonne)
                    + sim_econ::passenger_fee(leg_pax, from.passenger_fee);
            // Half the legs each way.
            let half = (flights / 2) as f64;
            let route_cost = Money::from_f64(
                per_leg * flights as f64
                    + (outbound_fee + inbound_fee) * half
                    + aircraft_type.price * content.economy.daily_maintenance_rate,
            );
            let route_revenue = route.price * pax as i64;

            route.window_passengers += pax;
            route.window_seats += route.daily_seats();
            route.window_profit += route_revenue - route_cost;
            route.pax_today = 0;

            passengers += pax;
            revenue += route_revenue;
            costs += route_cost;
        }

        // Wages, on the same terms the player pays them. A rival settles at
        // route level rather than per departure, but it has to carry the same
        // fixed cost or the player would be the only airline in the market
        // paying salaries - which is not a challenge, it is a handicap.
        costs += crate::staff::competitor_payroll(airline, content);

        // And their gate leases, owed on the same terms: the room is held
        // whether it was used today or not.
        costs += crate::slots::gate_cost_of(&airline.gates, content);

        // Advertising, budgeted the way an airline actually budgets it: a
        // share of turnover, set by what the airline is. The low-cost profile
        // buys share with its fares and barely advertises; the premium one
        // spends three times as much, because being thought of well is what it
        // sells. Self-limiting by construction - a share of revenue cannot
        // bankrupt an airline the way a fixed cost can, which is why it does
        // not have to enter the route ranking.
        let budget = Money::from_f64(
            airline.revenue_yesterday.units() * airline.personality.marketing_share(),
        );
        costs += budget;
        let seats: u32 = airline.routes.iter().map(|route| route.daily_seats()).sum();
        let target =
            sim_econ::marketing::brand_target(budget.units(), seats, &content.economy.marketing);
        airline.brand =
            sim_econ::marketing::brand_step(airline.brand, target, &content.economy.marketing);

        // Debt is serviced out of the same day's takings.
        let servicing = crate::credit::service(&mut airline.loans);
        airline.passengers_yesterday = passengers;
        airline.revenue_yesterday = revenue;
        airline.cash += revenue - costs - servicing.interest - servicing.principal;

        // Reputation drifts with how full the airline flew, exactly as the
        // player's does.
        let seats: u32 = airline.routes.iter().map(|r| r.daily_seats()).sum();
        let load = if seats == 0 {
            0.0
        } else {
            passengers as f32 / seats as f32
        };
        let target = (load * 100.0).clamp(20.0, 95.0);
        airline.reputation += (target - airline.reputation) * 0.02;

        if airline.cash.is_negative() {
            airline.bankrupt = true;
            airline.routes.clear();
            // The lender writes it off with the airline.
            airline.loans.clear();
            // And the airport takes the gates back. Room held by an airline
            // that has stopped flying would otherwise be reserved against
            // everybody for the rest of the campaign.
            airline.gates.clear();
        }
    }
}

/// Runs the strategy review for whichever rivals are due today.
pub fn review_competitors(world: &mut World, content: &Content) {
    let day = world.time.day();
    let reference = |distance_km: f32| sim_econ::reference_fare(distance_km, &content.economy);

    for index in 0..world.competitors.len() {
        // Staggered: airline 0 reviews on day 0, 7, 14; airline 1 on 1, 8, 15.
        if day % REVIEW_INTERVAL_DAYS != (index as u32) % REVIEW_INTERVAL_DAYS {
            continue;
        }
        if world.competitors[index].bankrupt {
            continue;
        }

        let reports = route_reports(world, content, index, day);
        let (options, plans) = market_options(world, content, index);
        let collateral = crate::credit::competitor_collateral(&world.competitors[index], content);
        let debt = world.competitors[index]
            .loans
            .iter()
            .fold(Money::ZERO, |sum, loan| sum + loan.outstanding);
        let situation = Situation {
            personality: world.competitors[index].personality,
            cash: world.competitors[index].cash.units(),
            reserve: CASH_RESERVE,
            // Headroom as seen for a purchase: the aircraft being bought counts
            // toward its own security, so this matches what `open_ai_route`
            // can actually arrange. A cheapest-aircraft stand-in keeps the two
            // in step without knowing which route wins the ranking yet.
            borrowable: crate::credit::purchase_headroom(collateral, debt, content).units(),
            max_routes: MAX_AI_ROUTES,
            route_count: world.competitors[index].routes.len(),
        };

        let decisions = sim_ai::decide(situation, &reports, &options, &reference);
        apply_decisions(world, content, index, &decisions, &plans, day);
        review_gates(world, content, index);
        review_fuel(world, content, index);

        // The review window closes here, whatever happened.
        for route in world.competitors[index].routes.iter_mut() {
            route.window_profit = Money::ZERO;
            route.window_passengers = 0;
            route.window_seats = 0;
        }
    }
}

/// Whether this airline fixes its fuel price today.
///
/// The rule is the one an airline treasurer would recognise and a player can
/// read off the same screen: hedge when fuel is cheap against its own history,
/// not when it is dear. Buying certainty at the top of the market is how an
/// airline locks in the worst price of the decade, and doing it on a rule
/// keeps the rivals from hedging perfectly - they commit on what the market
/// has done, like everybody else, and are sometimes wrong.
fn review_fuel(world: &mut World, content: &Content, index: usize) {
    if world.competitors[index].fuel_hedge.is_some() {
        return;
    }
    let params = &content.economy.fuel;
    if world.fuel.spot > params.mean_price * HEDGE_TRIGGER {
        return;
    }
    let airline = &world.competitors[index];
    let burn: f64 = airline
        .routes
        .iter()
        .filter_map(|route| {
            let aircraft_type = content.aircraft_type(&route.type_id)?;
            Some(
                sim_econ::fuel::litres(route.distance_km, aircraft_type.fuel_per_km)
                    * (route.daily_frequency * 2) as f64,
            )
        })
        .sum();
    if burn <= 0.0 {
        return;
    }
    let days = HEDGE_DAYS;
    world.competitors[index].fuel_hedge = Some(crate::world::FuelContract {
        litres_per_day: burn * airline.personality.hedge_share(),
        price_per_litre: params.contract_price(world.fuel.spot, days),
        days_remaining: days,
    });
}

/// Whether this airline takes on or gives up gates today.
///
/// Two things make this harder than it looks, and both are properties of the
/// mechanic rather than of the airline. A reservation is a total, not an
/// increment: it only keeps anybody out to the extent that it exceeds what the
/// airline is already flying, so at an airport it fills, an airline has to
/// reserve its whole position before it protects a single extra movement. And
/// half a position protects nothing at all - the money is spent and the room
/// is still on offer.
///
/// So the rule is all or nothing. Where an airport is filling up and the
/// airline has a hub there, it takes the whole holding at once or leaves it
/// alone; and it stops at one round trip of headroom, because reserving room
/// it has no plan for is rent paid to deny a market it was not going to
/// serve.
fn review_gates(world: &mut World, content: &Content, index: usize) {
    use crate::slots::Holder;
    let holder = Holder::Rival(index);
    let per_gate = content.economy.gates.movements_per_gate.max(1);

    // Give back room the airline no longer has a reason for. A lease runs
    // whether or not it is still wanted, so this is the counterpart of the
    // player's release button rather than a discount - and it catches the case
    // an airport-by-airport rule misses on its own: a holding that was a hub
    // when it was bought and is a spoke now, because the network grew
    // elsewhere.
    //
    // Released at half the share it is bought at, so an airline sitting on the
    // line does not buy and sell the same gates every week, paying the setup
    // each time.
    let usage_now = crate::slots::usage_of(world, holder);
    let flown: u32 = usage_now.values().sum();
    let held: Vec<AirportId> = world.competitors[index].gates.keys().copied().collect();
    for airport in held {
        let here = usage_now.get(&airport).copied().unwrap_or(0);
        if flown == 0 || (here as f64 / flown as f64) < GATE_HUB_SHARE / 2.0 {
            world.competitors[index].gates.remove(&airport);
        }
    }

    // The busiest airport this airline uses that is running short of room -
    // and only if it is genuinely a hub of its network.
    let usage = usage_now;
    let total = flown;
    let mut candidates: Vec<(AirportId, u32)> = usage
        .iter()
        .map(|(airport, used)| (*airport, *used))
        .filter(|(_, used)| total > 0 && *used as f64 / total as f64 >= GATE_HUB_SHARE)
        .filter(|(airport, _)| {
            let capacity = crate::slots::capacity(content, *airport);
            if capacity == 0 {
                return false;
            }
            let free = crate::slots::free_for(world, content, holder, *airport);
            (capacity - free.min(capacity)) as f64 / capacity as f64 >= GATE_PRESSURE
        })
        .collect();
    // Busiest first, and by code on a tie so the choice cannot depend on map
    // iteration order.
    candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.as_str().cmp(b.0.as_str())));

    let Some((airport, used)) = candidates.first().copied() else {
        return;
    };
    let Some(def) = content.airport(airport.as_str()) else {
        return;
    };

    // The whole position plus one round trip of headroom, in whole gates.
    let want = (used + per_gate).div_ceil(per_gate);
    let have = crate::slots::gates_of(world, holder, airport);
    if have >= want {
        return;
    }
    let more = want - have;
    if crate::slots::leasable_gates(world, content, holder, airport) < more {
        // Not enough spare room to complete the holding, and an incomplete one
        // is money for nothing. Wait rather than buy half of it.
        return;
    }

    let setup = Money::from_f64(content.economy.gates.setup_cost(def.catchment) * more as f64);
    // Paid for out of the same spare cash a new route comes from, and only if
    // a year of the lease is covered too. A gate that bankrupts the airline
    // holding it protects nothing.
    let year =
        Money::from_f64(content.economy.gates.daily_lease(def.catchment) * want as f64 * 365.0);
    let spare = world.competitors[index].cash - Money::from_f64(CASH_RESERVE);
    if setup + year > spare {
        return;
    }
    // And it has to stay affordable after today. Rent is owed for as long as
    // the holding lasts, so what matters is not the balance but the share of
    // the day's takings it would swallow.
    let daily = crate::slots::gate_cost_of(&world.competitors[index].gates, content)
        + Money::from_f64(content.economy.gates.daily_lease(def.catchment) * more as f64);
    if daily.units() > world.competitors[index].revenue_yesterday.units() * GATE_SHARE_OF_REVENUE {
        return;
    }
    world.competitors[index].cash -= setup;
    world.competitors[index].gates.insert(airport, want);
}

/// How each held route looks at review time, including what it would score if
/// it were being considered today. That last part is what lets an airline
/// compare what it has with what it could have, on one scale.
fn route_reports(world: &World, content: &Content, index: usize, day: u32) -> Vec<RouteReport> {
    let airline = &world.competitors[index];
    airline
        .routes
        .iter()
        .enumerate()
        .map(|(route_index, route)| {
            let load_factor = if route.window_seats == 0 {
                0.0
            } else {
                route.window_passengers as f32 / route.window_seats as f32
            };
            RouteReport {
                index: route_index,
                distance_km: route.distance_km,
                price: route.price.units(),
                load_factor,
                profit: route.window_profit.units(),
                age_days: day.saturating_sub(route.opened_day),
                touches_base: route.origin == airline.base || route.destination == airline.base,
                score: held_score(world, content, index, route),
            }
        })
        .collect()
}

/// Scores a route the airline already flies exactly as a candidate would be
/// scored, so the two are comparable.
fn held_score(world: &World, content: &Content, index: usize, route: &AiRoute) -> f64 {
    let airline = &world.competitors[index];
    let (Some(from), Some(to)) = (
        content.airport(route.origin.as_str()),
        content.airport(route.destination.as_str()),
    ) else {
        return 0.0;
    };
    let Some(aircraft_type) = content.aircraft_type(&route.type_id) else {
        return 0.0;
    };

    let date = world.date();
    let demand = sim_econ::base_daily_demand(
        from,
        to,
        route.distance_km,
        &content.economy,
        date.weekday(),
        date.month,
    );

    // Everyone else on the pair - the airline does not compete with itself.
    let key = pair_key(route.origin, route.destination);
    let mut rivals = 0u32;
    let mut charged = 0.0;
    for (_, player_route) in world.routes.iter() {
        if player_route.active && pair_key(player_route.origin, player_route.destination) == key {
            rivals += 1;
            charged += player_route.price.units();
        }
    }
    for (other, competitor) in world.competitors.iter().enumerate() {
        if other == index {
            continue;
        }
        for other_route in &competitor.routes {
            if pair_key(other_route.origin, other_route.destination) == key {
                rivals += 1;
                charged += other_route.price.units();
            }
        }
    }

    let flights = route.daily_frequency * 2;
    let per_leg = sim_econ::fuel_cost(
        route.distance_km,
        aircraft_type.fuel_per_km,
        world.fuel.spot,
    ) + sim_econ::crew_cost(
        route.distance_km,
        aircraft_type.cruise_kmh,
        content.economy.crew_cost_per_block_hour,
    ) + sim_econ::movement_fee(aircraft_type.mtow_t, from.movement_fee_per_tonne);
    let daily_seats = route.daily_seats();
    let expected = demand.min(daily_seats as f64);
    let daily_cost = per_leg * flights as f64
        + sim_econ::passenger_fee(expected as u32, to.passenger_fee)
        + aircraft_type.price * content.economy.daily_maintenance_rate
        + crew_payroll(aircraft_type.seats, content);

    let option = MarketOption {
        index: 0,
        distance_km: route.distance_km,
        demand,
        incumbents: rivals,
        incumbent_price: if rivals == 0 {
            None
        } else {
            Some(charged / rivals as f64)
        },
        touches_base: route.origin == airline.base || route.destination == airline.base,
        daily_cost,
        capex: aircraft_type.price,
        daily_seats,
    };
    sim_ai::opportunity_score(
        airline.personality,
        &option,
        sim_econ::reference_fare(route.distance_km, &content.economy),
    )
}

/// What opening a candidate would actually mean: which airport, which
/// aircraft, how often. Carried beside the score so nothing has to be
/// reconstructed from a distance afterwards.
#[derive(Debug, Clone)]
pub struct RoutePlan {
    pub origin: AirportId,
    pub destination: AirportId,
    pub type_id: String,
    pub seats: u32,
    pub daily_frequency: u32,
    pub distance_km: f32,
}

/// How many round trips a day one aircraft can actually fly this route.
///
/// Without this a rival would fly two round trips on a 4 500 km sector -
/// 18 000 km in a day, which no aircraft does - and long routes would look
/// several times more profitable than they are. The player is held to the same
/// physics by the clock; rivals need it stated, because they are settled once
/// a day rather than flown.
fn achievable_frequency(
    distance_km: f32,
    cruise_kmh: f32,
    turnaround_min: u32,
    wanted: u32,
) -> u32 {
    let leg = sim_ops::leg_minutes(distance_km, cruise_kmh);
    let round_trip = 2 * (leg + turnaround_min);
    if round_trip == 0 {
        return wanted;
    }
    (crate::time::MINUTES_PER_DAY / round_trip).min(wanted)
}

/// Candidate city pairs for one rival: everything reachable from its base that
/// it does not already fly.
fn market_options(
    world: &World,
    content: &Content,
    index: usize,
) -> (Vec<MarketOption>, Vec<RoutePlan>) {
    let airline = &world.competitors[index];
    // The base itself only has to exist; every origin is resolved in the loop
    // below, because rivals fly from their second hubs too.
    if content.airport(airline.base.as_str()).is_none() {
        return (Vec::new(), Vec::new());
    }
    let date = world.date();

    // Who is already on each pair, and what they charge. The count discounts
    // the opportunity; the fare is what makes an over-priced pair worth
    // entering at all.
    let market_on = |a: AirportId, b: AirportId| -> (u32, Option<f64>) {
        let key = pair_key(a, b);
        let mut count = 0u32;
        let mut total = 0.0;
        for (_, route) in world.routes.iter() {
            if route.active && pair_key(route.origin, route.destination) == key {
                count += 1;
                total += route.price.units();
            }
        }
        for (other, rival) in world.competitors.iter().enumerate() {
            if other == index {
                continue;
            }
            for route in &rival.routes {
                if pair_key(route.origin, route.destination) == key {
                    count += 1;
                    total += route.price.units();
                }
            }
        }
        if count == 0 {
            (0, None)
        } else {
            (count, Some(total / count as f64))
        }
    };

    // Airlines grow by building second hubs, not only by radiating from one
    // airport. Without this a rival can never contest a pair unless it happens
    // to be based at one end of it - so a player operating out of an airport
    // no competitor calls home is never challenged at all.
    let mut origins = vec![airline.base];
    let mut by_traffic: Vec<&AiRoute> = airline.routes.iter().collect();
    by_traffic.sort_by_key(|route| std::cmp::Reverse(route.daily_seats()));
    for route in by_traffic {
        for end in [route.origin, route.destination] {
            if origins.len() < MAX_ORIGINS && !origins.contains(&end) {
                origins.push(end);
            }
        }
    }

    let mut options = Vec::new();
    let mut plans = Vec::new();
    for from_id in origins {
        let Some(from) = content.airport(from_id.as_str()) else {
            continue;
        };
        for destination in content.airports() {
            if destination.code == from.code {
                continue;
            }
            let to = AirportId::new(&destination.code);
            if airline
                .routes
                .iter()
                .any(|r| pair_key(r.origin, r.destination) == pair_key(from_id, to))
            {
                continue;
            }

            let distance = distance_km(from, destination);
            let runway = from.runway_m.min(destination.runway_m);
            let demand = sim_econ::base_daily_demand(
                from,
                destination,
                distance,
                &content.economy,
                date.weekday(),
                date.month,
            );
            let (rivals, charged) = market_on(from_id, to);
            let fare = sim_econ::reference_fare(distance, &content.economy);

            // Size the aircraft to the market rather than to the price list. The
            // cheapest type that can reach a city is a 70-seat regional jet, and
            // flying one into a market that wants 300 seats a day is how an
            // airline concludes that busy short routes are not worth having.
            let mut best: Option<(f64, MarketOption, RoutePlan)> = None;
            for aircraft_type in content.aircraft_types() {
                if aircraft_type.range_km < distance || aircraft_type.min_runway_m > runway {
                    continue;
                }
                const WANTED_FREQUENCY: u32 = 2;
                let frequency = achievable_frequency(
                    distance,
                    aircraft_type.cruise_kmh,
                    aircraft_type.turnaround_min,
                    WANTED_FREQUENCY,
                );
                // And what the two aprons will actually take. A rival that
                // plans a schedule an airport has no room for would have it
                // refused later and never learn why - the candidate has to be
                // scored on the frequency it can really fly.
                let frequency = crate::slots::frequency_that_fits(
                    world,
                    content,
                    crate::slots::Holder::Rival(index),
                    from_id,
                    to,
                    frequency,
                );
                // A sector too long for even one round trip a day would need a
                // second aircraft, and a pair whose airports are full is not a
                // candidate at all. Either way, pass.
                if frequency == 0 {
                    continue;
                }

                let flights = frequency * 2;
                let daily_seats = aircraft_type.seats * flights;
                let per_leg =
                    sim_econ::fuel_cost(distance, aircraft_type.fuel_per_km, world.fuel.spot)
                        + sim_econ::crew_cost(
                            distance,
                            aircraft_type.cruise_kmh,
                            content.economy.crew_cost_per_block_hour,
                        )
                        + sim_econ::movement_fee(aircraft_type.mtow_t, from.movement_fee_per_tonne);
                // Passenger charges are part of what a route costs to run. Leaving
                // them out made every candidate look better than it was, and the
                // busiest airports best of all.
                let expected_passengers = demand.min(daily_seats as f64);
                let daily_cost = per_leg * flights as f64
                    + sim_econ::passenger_fee(
                        expected_passengers as u32,
                        destination.passenger_fee,
                    )
                    + aircraft_type.price * content.economy.daily_maintenance_rate
                    + crew_payroll(aircraft_type.seats, content);

                let candidate = MarketOption {
                    index: options.len(),
                    distance_km: distance,
                    demand,
                    incumbents: rivals,
                    incumbent_price: charged,
                    touches_base: from_id == airline.base || to == airline.base,
                    daily_cost,
                    capex: aircraft_type.price,
                    daily_seats,
                };
                let score = sim_ai::opportunity_score(airline.personality, &candidate, fare);
                if best
                    .as_ref()
                    .map_or(true, |(current, _, _)| score > *current)
                {
                    best = Some((
                        score,
                        candidate,
                        RoutePlan {
                            origin: from_id,
                            destination: to,
                            type_id: aircraft_type.id.clone(),
                            seats: aircraft_type.seats,
                            daily_frequency: frequency,
                            distance_km: distance,
                        },
                    ));
                }
            }

            if let Some((_, option, plan)) = best {
                options.push(option);
                plans.push(plan);
            }
        }
    }
    (options, plans)
}

fn apply_decisions(
    world: &mut World,
    content: &Content,
    index: usize,
    decisions: &[Decision],
    plans: &[RoutePlan],
    day: u32,
) {
    // Closures are applied back to front so earlier indices stay valid.
    let mut closing: Vec<usize> = decisions
        .iter()
        .filter_map(|d| match d {
            Decision::Close { route } => Some(*route),
            _ => None,
        })
        .collect();
    closing.sort_unstable();
    closing.dedup();

    // Aircraft freed by a closure, by type. An airline that drops one route
    // for a better one keeps the aeroplane and flies it there.
    //
    // It used to sell at 60 % of list and buy the replacement at 100 %, which
    // destroys 40 % of an airframe's value to move it across the map. No
    // airline does that, and the ones that could least afford it - exactly the
    // small regionals that make a market contested - simply stopped trading
    // routes at all. That is what emptied the player's markets when salaries
    // arrived: wages took away the spare cash that used to paper over the
    // loss, and the swap became unaffordable rather than merely wasteful.
    let mut freed: Vec<String> = Vec::new();

    for &route in closing.iter().rev() {
        let airline = &mut world.competitors[index];
        if route >= airline.routes.len() {
            continue;
        }
        let removed = airline.routes.remove(route);
        freed.push(removed.type_id);
    }

    // Anything not redeployed below is sold at the end.

    for decision in decisions {
        match decision {
            Decision::Reprice { route, price } => {
                if closing.contains(route) {
                    continue;
                }
                // Indices shift when routes close, so a reprice aimed past the
                // end is dropped rather than applied to the wrong route.
                let shift = closing.iter().filter(|closed| *closed < route).count();
                let target = route.saturating_sub(shift);
                if let Some(entry) = world.competitors[index].routes.get_mut(target) {
                    entry.price = Money::from_f64(*price);
                }
            }
            Decision::Open { option } => {
                let Some(plan) = plans.get(*option) else {
                    continue;
                };
                // Reuse a freed aircraft of the right type if there is one.
                let reused = freed.iter().position(|type_id| *type_id == plan.type_id);
                if let Some(slot) = reused {
                    freed.remove(slot);
                    open_ai_route_with_aircraft(world, content, index, plan, day);
                } else {
                    open_ai_route(world, content, index, plan, day);
                }
            }
            Decision::Close { .. } => {}
        }
    }

    // Whatever was not redeployed goes back to the used market.
    for type_id in freed {
        if let Some(aircraft_type) = content.aircraft_type(&type_id) {
            world.competitors[index].cash +=
                Money::from_f64(aircraft_type.price * CLOSURE_RECOVERY);
        }
    }
}

/// Opens a route with an aircraft the airline already owns, so no purchase and
/// no financing is involved.
fn open_ai_route_with_aircraft(
    world: &mut World,
    content: &Content,
    index: usize,
    plan: &RoutePlan,
    day: u32,
) {
    let price = sim_ai::target_price(
        world.competitors[index].personality,
        sim_econ::reference_fare(plan.distance_km, &content.economy),
        0.7,
    );
    push_ai_route(&mut world.competitors[index], plan, price, day);
}

/// The route record itself, shared by the buying and the redeploying paths so
/// the two cannot drift.
fn push_ai_route(airline: &mut Competitor, plan: &RoutePlan, price: f64, day: u32) {
    airline.routes.push(AiRoute {
        origin: plan.origin,
        destination: plan.destination,
        distance_km: plan.distance_km,
        price: Money::from_f64(price),
        type_id: plan.type_id.clone(),
        seats: plan.seats,
        daily_frequency: plan.daily_frequency,
        opened_day: day,
        pax_today: 0,
        window_profit: Money::ZERO,
        window_passengers: 0,
        window_seats: 0,
    });
}

fn open_ai_route(world: &mut World, content: &Content, index: usize, plan: &RoutePlan, day: u32) {
    let Some(aircraft_type) = content.aircraft_type(&plan.type_id) else {
        return;
    };
    let price = sim_ai::target_price(
        world.competitors[index].personality,
        sim_econ::reference_fare(plan.distance_km, &content.economy),
        0.7,
    );

    // Pay what it can and finance the rest, the way the industry actually buys
    // aircraft. Without this a rival that has spent its cash is frozen, however
    // good the route.
    let list_price = Money::from_f64(aircraft_type.price);
    let spare = world.competitors[index].cash - Money::from_f64(CASH_RESERVE);
    if list_price > spare {
        let collateral = crate::credit::competitor_collateral(&world.competitors[index], content);
        let debt = world.competitors[index]
            .loans
            .iter()
            .fold(Money::ZERO, |sum, loan| sum + loan.outstanding);
        let shortfall = list_price - spare.max(Money::ZERO);
        // The aircraft secures its own financing, so a small airline can buy
        // its second one instead of needing half the price in cash first.
        match crate::credit::arrange_for_purchase(
            shortfall, collateral, list_price, debt, day, content,
        ) {
            Some(loan) => {
                world.competitors[index].cash += shortfall;
                world.competitors[index].loans.push(loan);
            }
            // The review cleared this as affordable, but the lender disagrees -
            // collateral can have moved since. Walk away rather than overdraw.
            None => return,
        }
    }

    let airline = &mut world.competitors[index];
    airline.cash -= list_price;
    push_ai_route(airline, plan, price, day);
}

/// How many routes a rival starts the campaign already flying.
const INITIAL_ROUTES: usize = 3;

/// Gives every rival the network an established airline would already have.
///
/// Without this they start empty, and the cautious profiles never open
/// anything at all: their required margin is measured against routes that do
/// not exist yet. Seeding uses the same scoring the reviews use, just without
/// the threshold - so a rival's starting network is the one it would have
/// built, only sooner.
pub fn build_initial_networks(world: &mut World, content: &Content) {
    for index in 0..world.competitors.len() {
        for _ in 0..INITIAL_ROUTES {
            let (options, plans) = market_options(world, content, index);
            let spendable = world.competitors[index].cash.units() - CASH_RESERVE;
            let personality = world.competitors[index].personality;
            let reference =
                |distance_km: f32| sim_econ::reference_fare(distance_km, &content.economy);

            let best = options
                .iter()
                .filter(|option| option.capex <= spendable)
                .map(|option| {
                    (
                        sim_ai::opportunity_score(
                            personality,
                            option,
                            reference(option.distance_km),
                        ),
                        option,
                    )
                })
                .filter(|(score, _)| *score > 0.0)
                .max_by(|a, b| a.0.total_cmp(&b.0));

            let Some((_, option)) = best else { break };
            let Some(plan) = plans.get(option.index) else {
                break;
            };
            open_ai_route(world, content, index, plan, 0);
        }
    }
}

/// Builds the rivals a campaign starts with, before their networks are seeded.
pub fn seed_competitors(content: &Content) -> Vec<Competitor> {
    content
        .competitors
        .iter()
        .filter_map(|seed| {
            let personality = Personality::parse(&seed.personality)?;
            Some(Competitor {
                name: seed.name.clone(),
                personality,
                base: AirportId::new(&seed.base),
                reputation: seed.reputation,
                cash: Money::from_f64(seed.cash),
                loans: Vec::new(),
                routes: Vec::new(),
                passengers_yesterday: 0,
                revenue_yesterday: Money::ZERO,
                brand: 0.0,
                gates: std::collections::BTreeMap::new(),
                fuel_hedge: None,
                bankrupt: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::{new_campaign, Sim};
    use crate::time::Date;

    fn campaign() -> Sim {
        new_campaign(
            "Market Air",
            "EDDF",
            Date {
                year: 2000,
                month: 6,
                day: 1,
            },
            77,
            Content::embedded().unwrap(),
        )
        .expect("campaign starts")
    }

    /// Opens EDDF-EDDH with one aircraft and returns the passengers the player
    /// carried on the day that follows.
    fn flown_day(sim: &mut Sim) -> u32 {
        sim.apply(Command::SkipDay);
        sim.world().history.last().expect("a closed day").passengers
    }

    fn player_on_eddh(sim: &mut Sim, price: f64) {
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price,
            daily_frequency: 4,
        });
        let snap = sim.snapshot();
        // The whole fleet, so the route has more seats than its share of the
        // demand. A capacity-constrained route fills either way and would hide
        // exactly the effect these tests are looking for.
        for aircraft in &snap.aircraft {
            sim.apply(Command::AssignAircraft {
                aircraft_id: aircraft.id.clone(),
                route_id: snap.routes[0].id.clone(),
            });
        }
    }

    fn rival_on_eddh(sim: &mut Sim, price: f64) {
        sim.world_mut().competitors[0].routes.push(AiRoute {
            origin: AirportId::new("EDDF"),
            destination: AirportId::new("EDDH"),
            distance_km: 412.0,
            price: Money::from_f64(price),
            type_id: "nb-150".into(),
            seats: 150,
            daily_frequency: 4,
            opened_day: 0,
            pax_today: 0,
            window_profit: Money::ZERO,
            window_passengers: 0,
            window_seats: 0,
        });
    }

    #[test]
    fn a_campaign_starts_with_rivals_already_flying() {
        let sim = campaign();
        let world = sim.world();
        assert!(world.competitors.len() >= 4, "rivals should exist");
        assert!(
            world.competitors.iter().all(|c| !c.routes.is_empty()),
            "every rival should start with a network"
        );
    }

    /// The point of the whole module: a rival on the same city pair takes
    /// passengers from the player through the demand model, not through a
    /// penalty bolted on afterwards.
    #[test]
    fn a_rival_on_the_same_pair_takes_passengers() {
        let mut alone = campaign();
        player_on_eddh(&mut alone, 95.0);
        let uncontested = flown_day(&mut alone);

        let mut contested = campaign();
        // The rival goes on the pair first; assigning the aircraft then
        // allocates the day with both offers present.
        rival_on_eddh(&mut contested, 95.0);
        player_on_eddh(&mut contested, 95.0);
        let with_rival = flown_day(&mut contested);

        assert!(uncontested > 0, "the uncontested day should carry someone");
        assert!(
            with_rival < uncontested,
            "a rival on the pair should cost the player passengers: {with_rival} vs {uncontested}"
        );
    }

    /// Undercutting has to work in the player's favour too, or the price
    /// controls on the route screen mean nothing.
    #[test]
    fn undercutting_a_rival_wins_passengers_back() {
        let build = |player_price: f64| {
            let mut sim = campaign();
            rival_on_eddh(&mut sim, 95.0);
            player_on_eddh(&mut sim, player_price);
            sim
        };

        let mut dear = build(130.0);
        let mut cheap = build(70.0);
        assert!(
            flown_day(&mut cheap) > flown_day(&mut dear),
            "the cheaper offer should carry more people"
        );
    }

    #[test]
    fn a_bankrupt_rival_stops_flying() {
        let mut sim = campaign();
        // Far enough under that no plausible day of trading climbs back out.
        sim.world_mut().competitors[0].cash = Money::from_units(-500_000_000);
        sim.world_mut().competitors[0]
            .gates
            .insert(AirportId::new("EDDH"), 2);
        sim.apply(Command::SkipDay);
        let rival = &sim.world().competitors[0];
        assert!(rival.bankrupt);
        assert!(rival.routes.is_empty(), "a bankrupt airline stops flying");
        assert!(
            rival.gates.is_empty(),
            "and the airport takes its room back, or it stays reserved against              everybody for the rest of the campaign"
        );
    }

    /// The asymmetry this closes: for two systems the player was the only
    /// airline that could reserve capacity.
    #[test]
    fn rivals_take_on_gates_of_their_own() {
        let mut sim = campaign();
        for _ in 0..(4 * 365) {
            sim.apply(Command::SkipDay);
        }
        let holders: Vec<&crate::world::Competitor> = sim
            .world()
            .competitors
            .iter()
            .filter(|airline| !airline.gates.is_empty())
            .collect();
        assert!(
            !holders.is_empty(),
            "no rival reserved room anywhere in four years"
        );
        // And only where it matters. A holding at an airport an airline barely
        // uses is rent paid to deny a market it was not going to serve, which
        // is the mistake the first version of the rule made everywhere.
        for airline in holders {
            let usage = crate::slots::usage_of(
                sim.world(),
                crate::slots::Holder::Rival(
                    sim.world()
                        .competitors
                        .iter()
                        .position(|other| other.name == airline.name)
                        .expect("the airline is in the list"),
                ),
            );
            let total: u32 = usage.values().sum();
            for airport in airline.gates.keys() {
                let here = usage.get(airport).copied().unwrap_or(0);
                assert!(
                    total > 0 && here as f64 / total as f64 >= GATE_HUB_SHARE / 2.0,
                    "{} holds gates at {airport}, where it flies {here} of {total} movements",
                    airline.name
                );
            }
        }
    }

    /// A lease is owed until it is given back, so an airline that stops flying
    /// somewhere has to stop paying for it.
    #[test]
    fn a_rival_gives_back_gates_where_it_no_longer_flies() {
        let mut sim = campaign();
        let ghost = AirportId::new("KORD");
        sim.world_mut().competitors[0].gates.insert(ghost, 3);
        // Long enough for the airline to reach its own review day.
        for _ in 0..(REVIEW_INTERVAL_DAYS + 1) {
            sim.apply(Command::SkipDay);
        }
        assert!(
            !sim.world().competitors[0].gates.contains_key(&ghost),
            "room at an airport it does not serve should have been handed back"
        );
    }

    #[test]
    fn a_rival_pays_for_the_gates_it_holds() {
        let mut sim = campaign();
        sim.world_mut().competitors[0]
            .gates
            .insert(AirportId::new("EDDH"), 2);
        let with_gates = sim.world().competitors[0].cash;
        sim.apply(Command::SkipDay);
        let after = sim.world().competitors[0].cash;

        let mut without = campaign();
        let before = without.world().competitors[0].cash;
        without.apply(Command::SkipDay);
        let plain = without.world().competitors[0].cash;

        let lease =
            crate::slots::gate_cost_of(&sim.world().competitors[0].gates.clone(), sim.content());
        assert!(lease > Money::ZERO, "two gates are not free");
        assert_eq!(
            (with_gates - after) - (before - plain),
            lease,
            "the rival should be charged exactly the lease, on the same terms as the player"
        );
    }

    /// Short routes have to be able to win the ranking against long ones.
    ///
    /// The candidate score is a ratio, so it should not care about distance in
    /// itself - but it quietly did: with a linear fare curve a 5000 km ticket
    /// was worth five 1000 km ones, and every airline ended up flying nothing
    /// but long-haul. This pins the distribution at the start of a campaign,
    /// where every rival is in the same state.
    #[test]
    fn the_candidate_ranking_does_not_favour_distance() {
        let content = Content::embedded().unwrap();
        let sim = campaign();

        // Best score per distance band, across every rival.
        let bands = [
            (0.0, 700.0),
            (700.0, 1500.0),
            (1500.0, 3000.0),
            (3000.0, 6000.0),
        ];
        let mut best = [0.0f64; 4];
        for index in 0..sim.world().competitors.len() {
            for candidate in candidate_report(sim.world(), &content, index) {
                for (band, range) in bands.iter().enumerate() {
                    if candidate.option.distance_km >= range.0
                        && candidate.option.distance_km < range.1
                    {
                        best[band] = best[band].max(candidate.score);
                    }
                }
            }
        }

        assert!(
            best.iter().all(|score| *score > 0.0),
            "every distance band should offer something worth flying: {best:?}"
        );
        let high = best.iter().cloned().fold(f64::MIN, f64::max);
        let low = best.iter().cloned().fold(f64::MAX, f64::min);
        assert!(
            high / low < 2.0,
            "the best short route should be within a factor of two of the best long one: {best:?}"
        );
    }

    /// The player's own routes have to be worth attacking, or competition can
    /// only ever happen somewhere the player is not.
    #[test]
    fn a_players_route_ranks_among_a_rivals_best_options() {
        let content = Content::embedded().unwrap();
        let mut sim = campaign();
        // Hamburg is Hanseatic Air's base, so it is the rival that could fly
        // this pair. Price it the way a player who has noticed the demand
        // would.
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 119.0,
            daily_frequency: 4,
        });
        let snap = sim.snapshot();
        sim.apply(Command::AssignAircraft {
            aircraft_id: snap.aircraft[0].id.clone(),
            route_id: snap.routes[0].id.clone(),
        });

        let hanseatic = sim
            .world()
            .competitors
            .iter()
            .position(|c| c.base == AirportId::new("EDDH"))
            .expect("a rival based in Hamburg");

        let mut candidates = candidate_report(sim.world(), &content, hanseatic);
        candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
        let rank = candidates
            .iter()
            .position(|candidate| {
                candidate.plan.destination == AirportId::new("EDDF")
                    || candidate.plan.origin == AirportId::new("EDDF")
            })
            .expect("the player's pair should be a candidate at all");

        // The top third, not the top spot: the rival has dozens of options and
        // only opens one per review. What matters is that the player's pair
        // competes for that slot rather than being buried.
        assert!(
            rank < candidates.len() / 3,
            "a well-priced pair on the rival's doorstep ranked {} of {}",
            rank + 1,
            candidates.len()
        );
    }

    /// The milestone this module exists for: a player sitting on well-priced
    /// pairs eventually gets company.
    ///
    /// Pinned to a specific campaign, and honestly so. Entry is not guaranteed
    /// in every world - a rival has to be based near the player, be solvent
    /// enough to buy an aircraft, and rank the pair top of a list of eighty.
    /// This is the scenario the behaviour was measured in; the seed makes it
    /// reproducible rather than lucky.
    ///
    /// It took financing to make this true at all. Rivals turn their cash into
    /// aircraft, and without credit a small one can never buy its second, so
    /// the airlines positioned to challenge the player stayed frozen at two
    /// routes however good the opportunity looked.
    #[test]
    fn a_rival_enters_the_players_market_in_the_measured_scenario() {
        let mut sim = new_campaign(
            "Testbench Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            20_260_906,
            Content::embedded().unwrap(),
        )
        .expect("campaign starts");

        for (destination, price, frequency) in [("EDDH", 119.0, 4), ("LOWW", 149.0, 3)] {
            sim.apply(Command::OpenRoute {
                origin: "EDDF".into(),
                destination: destination.into(),
                price,
                daily_frequency: frequency,
            });
        }
        let snapshot = sim.snapshot();
        for (aircraft, route) in snapshot.aircraft.iter().zip(snapshot.routes.iter()) {
            sim.apply(Command::AssignAircraft {
                aircraft_id: aircraft.id.clone(),
                route_id: route.id.clone(),
            });
        }

        let mut contested_days = 0;
        for _ in 0..(10 * 365) {
            sim.apply(Command::SkipDay);
            // The same minimum upkeep the test bench does, or the routes go
            // dark and stop being worth competing for.
            let snapshot = sim.snapshot();
            let routes: Vec<String> = snapshot.routes.iter().map(|r| r.id.clone()).collect();
            for (index, aircraft) in snapshot.aircraft.iter().enumerate() {
                if aircraft.status != "idle" {
                    continue;
                }
                if aircraft.condition < 55.0 {
                    sim.apply(Command::SendToMaintenance {
                        aircraft_id: aircraft.id.clone(),
                    });
                } else if aircraft.route_id.is_none() && !routes.is_empty() {
                    sim.apply(Command::AssignAircraft {
                        aircraft_id: aircraft.id.clone(),
                        route_id: routes[index % routes.len()].clone(),
                    });
                }
            }
            if sim
                .snapshot()
                .routes
                .iter()
                .any(|route| route.competing_offers > 0)
            {
                contested_days += 1;
            }
        }
        assert!(
            contested_days > 100,
            "a rival should hold a position against the player for a meaningful              stretch of a ten-year campaign, saw {contested_days} days"
        );
    }

    /// Rivals have to be able to grow past their opening cash, or the market
    /// ossifies into whatever the content file happened to fund.
    #[test]
    fn rivals_grow_their_networks_over_a_campaign() {
        let mut sim = campaign();
        let at_start: usize = sim.world().competitors.iter().map(|c| c.routes.len()).sum();
        for _ in 0..(3 * 365) {
            sim.apply(Command::SkipDay);
        }
        let later: usize = sim.world().competitors.iter().map(|c| c.routes.len()).sum();
        assert!(
            later > at_start * 2,
            "networks should grow well past their opening size: {at_start} -> {later}"
        );
    }

    #[test]
    fn rivals_only_fly_pairs_their_aircraft_can_reach() {
        let mut sim = campaign();
        for _ in 0..120 {
            sim.apply(Command::SkipDay);
        }
        let content = Content::embedded().unwrap();
        for airline in &sim.world().competitors {
            for route in &airline.routes {
                let aircraft = content
                    .aircraft_type(&route.type_id)
                    .expect("route uses a known type");
                assert!(
                    aircraft.range_km >= route.distance_km,
                    "{} flies {} km with a {} km aircraft",
                    airline.name,
                    route.distance_km,
                    aircraft.range_km
                );
                let legs = sim_ops::leg_minutes(route.distance_km, aircraft.cruise_kmh);
                let day = 2 * route.daily_frequency * (legs + aircraft.turnaround_min);
                assert!(
                    day <= crate::time::MINUTES_PER_DAY,
                    "{} schedules {} minutes of flying a day on one aircraft",
                    airline.name,
                    day
                );
            }
        }
    }
}
