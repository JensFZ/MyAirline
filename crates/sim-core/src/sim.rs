//! The orchestrator: the one place where world state changes.
//!
//! Everything else in the workspace is either data (`sim-content`) or a pure
//! rule function (`sim-econ`, `sim-ops`, `sim-ai`). Keeping all mutation here
//! is what makes the determinism guarantee checkable: given a seed and a list
//! of commands, this file is the entire causal chain.

use crate::bridge_id::{decode, encode};
use crate::command::{Command, Rejection};
use crate::event::Event;
use crate::ids::{AircraftId, AirportId, RouteId};
use crate::money::Money;
use crate::rng::Stream;
use crate::snapshot::Snapshot;
use crate::time::Date;
use crate::world::{Aircraft, AircraftStatus, DayLedger, Route, World};
use sim_content::{distance_km, Content};
use sim_ops::LegBlocker;

/// Aircraft only depart within this window. Without it, a fleet would fly
/// round the clock and load factors would never reflect a realistic schedule.
const FIRST_DEPARTURE_MINUTE: u32 = 360; // 06:00
const LAST_DEPARTURE_MINUTE: u32 = 1_320; // 22:00

/// Two years of daily ledgers is enough for every chart the UI draws; beyond
/// that the history would grow a save file without anyone reading it.
const HISTORY_DAYS: usize = 730;

pub struct Sim {
    world: World,
    content: Content,
}

impl Sim {
    pub fn new(world: World, content: Content) -> Self {
        let mut sim = Self { world, content };
        // A fresh world starts at midnight, so give day 0 its schedule and
        // demand right away rather than only after the first rollover.
        sim.begin_day();
        sim
    }

    /// Reconstructs a `Sim` around a world loaded from a save.
    ///
    /// Unlike `new`, this does not call `begin_day()`: that world's day was
    /// already begun before it was saved, and doing it again would redraw the
    /// competitor-allocation RNG a second time and reset today's route
    /// counters - silently diverging from an uninterrupted run of the same
    /// campaign.
    pub fn resume(world: World, content: Content) -> Self {
        Self { world, content }
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// Mutable access to the world, for tests and tools that need to arrange a
    /// situation the command set cannot reach - putting a rival on a specific
    /// city pair, for instance. Not used by the game itself.
    #[doc(hidden)]
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn content(&self) -> &Content {
        &self.content
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot::of(&self.world, &self.content)
    }

    /// The finance report. Separate from the snapshot because it carries the
    /// whole history and is only wanted when someone opens the screen.
    pub fn finance(&self) -> crate::finance::FinanceReport {
        crate::finance::FinanceReport::of(&self.world, &self.content)
    }

    pub fn apply(&mut self, command: Command) -> Vec<Event> {
        let mut events = Vec::new();
        if let Err(reason) = self.dispatch(command, &mut events) {
            events.push(Event::CommandRejected { reason });
        }
        events
    }

    fn dispatch(&mut self, command: Command, events: &mut Vec<Event>) -> Result<(), Rejection> {
        // Who has a crew is a function of the fleet, the network and the
        // headcounts, so anything that changes one of those has to redecide
        // it. Done once here rather than at each call site: a command added
        // later would otherwise quietly fly an aircraft with nobody on board.
        let structural = !matches!(command, Command::Tick { .. });
        let result = self.dispatch_inner(command, events);
        if structural && result.is_ok() {
            crate::staff::recrew(&mut self.world, &self.content);
        }
        result
    }

    fn dispatch_inner(
        &mut self,
        command: Command,
        events: &mut Vec<Event>,
    ) -> Result<(), Rejection> {
        match command {
            Command::Tick { minutes } => {
                self.tick(minutes, events);
                Ok(())
            }
            Command::SkipDay => {
                self.tick(self.world.time.minutes_until_next_day(), events);
                Ok(())
            }
            Command::OpenRoute {
                origin,
                destination,
                price,
                daily_frequency,
            } => self.open_route(&origin, &destination, price, daily_frequency),
            Command::CloseRoute { route_id } => {
                let id: RouteId = self.route_id(&route_id)?;
                // Aircraft are released rather than stranded: an aircraft
                // pointing at a closed route would silently stop earning.
                for (_, aircraft) in self.world.aircraft.iter_mut() {
                    if aircraft.route == Some(id) {
                        aircraft.route = None;
                    }
                }
                self.world.routes.remove(id);
                Ok(())
            }
            Command::SetRoutePrice { route_id, price } => {
                if !(1.0..=100_000.0).contains(&price) {
                    return Err(Rejection::OutOfRange {
                        what: "price".into(),
                    });
                }
                let id = self.route_id(&route_id)?;
                self.world.routes[id].price = Money::from_f64(price);
                self.replan_market();
                Ok(())
            }
            Command::SetRouteFrequency {
                route_id,
                daily_frequency,
            } => {
                if !(1..=24).contains(&daily_frequency) {
                    return Err(Rejection::OutOfRange {
                        what: "dailyFrequency".into(),
                    });
                }
                let id = self.route_id(&route_id)?;
                let route = &self.world.routes[id];
                // The route's own movements come out of the count first, so
                // raising a frequency is checked against what it would newly
                // need rather than against itself.
                if let Some((airport, needed, available)) = crate::slots::blocking_airport(
                    &self.world,
                    &self.content,
                    route.origin,
                    route.destination,
                    daily_frequency,
                    Some(id),
                ) {
                    return Err(Rejection::NoSlots {
                        airport: airport.to_string(),
                        needed,
                        available,
                    });
                }
                self.world.routes[id].daily_frequency = daily_frequency;
                self.replan_market();
                Ok(())
            }
            Command::BuyAircraft { type_id } => self.buy_aircraft(&type_id),
            Command::SellAircraft { aircraft_id } => {
                let id = self.aircraft_id(&aircraft_id)?;
                if !matches!(self.world.aircraft[id].status, AircraftStatus::Idle) {
                    return Err(Rejection::AircraftBusy);
                }
                let aircraft = &self.world.aircraft[id];
                let list_price = self
                    .content
                    .aircraft_type(&aircraft.type_id)
                    .map(|t| t.price)
                    .unwrap_or(0.0);
                // Resale tracks condition, with a fixed haircut for the fact
                // that it is now a used aircraft.
                let resale =
                    Money::from_f64(list_price * 0.72 * (aircraft.condition as f64 / 100.0));
                self.world.airline.cash += resale;
                self.world.today.aircraft_sold += resale;
                self.world.aircraft.remove(id);
                Ok(())
            }
            Command::AssignAircraft {
                aircraft_id,
                route_id,
            } => {
                let ac_id = self.aircraft_id(&aircraft_id)?;
                let rt_id = self.route_id(&route_id)?;
                if !matches!(self.world.aircraft[ac_id].status, AircraftStatus::Idle) {
                    return Err(Rejection::AircraftBusy);
                }
                self.world.aircraft[ac_id].route = Some(rt_id);
                // The route's schedule depends on how many aircraft serve it,
                // so it has to be recomputed now rather than at next midnight
                // — otherwise a route opened and staffed today flies nothing.
                self.replan_market();
                Ok(())
            }
            Command::UnassignAircraft { aircraft_id } => {
                let id = self.aircraft_id(&aircraft_id)?;
                let previous = self.world.aircraft[id].route.take();
                if previous.is_some() {
                    self.replan_market();
                }
                Ok(())
            }
            Command::LeaseGates { airport, count } => self.lease_gates(&airport, count),
            Command::ReleaseGates { airport, count } => self.release_gates(&airport, count),
            Command::AcceptCharter {
                charter_id,
                aircraft_id,
            } => {
                let charter_id: crate::ids::CharterId = decode(&charter_id)
                    .filter(|id| self.world.charters.contains_key(*id))
                    .ok_or(Rejection::CharterGone)?;
                let aircraft = self.aircraft_id(&aircraft_id)?;
                if !matches!(
                    self.world.charters[charter_id].state,
                    crate::world::CharterState::Offered
                ) {
                    return Err(Rejection::CharterGone);
                }
                let charter = self.world.charters[charter_id].clone();
                crate::charter::check(&self.world, &self.content, &charter, aircraft)?;
                self.world.charters[charter_id].state = crate::world::CharterState::Accepted {
                    aircraft,
                    delivered: false,
                };
                self.world.aircraft[aircraft].charter = Some(charter_id);
                Ok(())
            }
            Command::BuyFuelContract {
                litres_per_day,
                days,
            } => {
                if !litres_per_day.is_finite() || litres_per_day <= 0.0 {
                    return Err(Rejection::OutOfRange {
                        what: "litresPerDay".into(),
                    });
                }
                if days == 0 || days > self.content.economy.fuel.max_contract_days {
                    return Err(Rejection::OutOfRange {
                        what: "days".into(),
                    });
                }
                let price = self
                    .content
                    .economy
                    .fuel
                    .contract_price(self.world.fuel.spot, days);
                self.world
                    .airline
                    .fuel_contracts
                    .push(crate::world::FuelContract {
                        litres_per_day,
                        price_per_litre: price,
                        days_remaining: days,
                    });
                Ok(())
            }
            Command::SetMarketingBudget { daily } => {
                if !daily.is_finite() || daily < 0.0 {
                    return Err(Rejection::OutOfRange {
                        what: "daily".into(),
                    });
                }
                self.world.airline.marketing_budget = Money::from_f64(daily);
                Ok(())
            }
            Command::BuildHangar { airport, bays } => self.build_hangar(&airport, bays),
            Command::CloseHangar { airport, bays } => self.close_hangar(&airport, bays),
            Command::HireStaff { role, count } => self.hire_staff(&role, count),
            Command::FireStaff { role, count } => self.fire_staff(&role, count),
            Command::TakeLoan { amount } => {
                if !(1.0..=1e12).contains(&amount) {
                    return Err(Rejection::OutOfRange {
                        what: "amount".into(),
                    });
                }
                let collateral = crate::credit::player_collateral(&self.world, &self.content);
                let debt = self.world.airline.debt();
                let amount = Money::from_f64(amount);
                let loan = crate::credit::arrange(
                    amount,
                    collateral,
                    debt,
                    self.world.time.day(),
                    &self.content,
                )
                .ok_or_else(|| Rejection::CreditLimitExceeded {
                    limit: crate::credit::headroom(collateral, debt, &self.content).units(),
                })?;
                self.world.airline.cash += amount;
                self.world.today.borrowed += amount;
                self.world.airline.loans.push(loan);
                Ok(())
            }
            Command::RepayLoan { amount } => {
                if amount <= 0.0 {
                    return Err(Rejection::OutOfRange {
                        what: "amount".into(),
                    });
                }
                if self.world.airline.loans.is_empty() {
                    return Err(Rejection::NoDebt);
                }
                let mut left = Money::from_f64(amount).min(self.world.airline.debt());
                if left > self.world.airline.cash {
                    return Err(Rejection::InsufficientFunds {
                        needed: left.units(),
                        available: self.world.airline.cash.units(),
                    });
                }
                // Oldest first: it is the one that has been accruing longest.
                for loan in self.world.airline.loans.iter_mut() {
                    if left <= Money::ZERO {
                        break;
                    }
                    let paid = left.min(loan.outstanding);
                    loan.outstanding -= paid;
                    left -= paid;
                    self.world.airline.cash -= paid;
                    self.world.today.principal_repaid += paid;
                }
                self.world.airline.loans.retain(|loan| !loan.is_settled());
                Ok(())
            }
            Command::SendToMaintenance { aircraft_id } => {
                let id = self.aircraft_id(&aircraft_id)?;
                if !matches!(self.world.aircraft[id].status, AircraftStatus::Idle) {
                    return Err(Rejection::AircraftBusy);
                }
                // Where the aircraft is standing decides the price: in one of
                // the free bays the airline built, or bought in at the going
                // rate exactly as it always was.
                let quoted = crate::hangars::visit(&self.world, &self.content, id);
                if self.world.airline.cash < quoted.cost {
                    return Err(Rejection::InsufficientFunds {
                        needed: quoted.cost.units(),
                        available: self.world.airline.cash.units(),
                    });
                }
                self.send_to_shop(id, quoted);
                Ok(())
            }
        }
    }

    // ---- command helpers -------------------------------------------------

    fn route_id(&self, raw: &str) -> Result<RouteId, Rejection> {
        decode::<RouteId>(raw)
            .filter(|id| self.world.routes.contains_key(*id))
            .ok_or_else(|| Rejection::UnknownEntity {
                id: raw.to_string(),
            })
    }

    fn aircraft_id(&self, raw: &str) -> Result<AircraftId, Rejection> {
        decode::<AircraftId>(raw)
            .filter(|id| self.world.aircraft.contains_key(*id))
            .ok_or_else(|| Rejection::UnknownEntity {
                id: raw.to_string(),
            })
    }

    fn open_route(
        &mut self,
        origin: &str,
        destination: &str,
        price: f64,
        daily_frequency: u32,
    ) -> Result<(), Rejection> {
        if origin.eq_ignore_ascii_case(destination) {
            return Err(Rejection::DegenerateRoute);
        }
        if !(1.0..=100_000.0).contains(&price) {
            return Err(Rejection::OutOfRange {
                what: "price".into(),
            });
        }
        if !(1..=24).contains(&daily_frequency) {
            return Err(Rejection::OutOfRange {
                what: "dailyFrequency".into(),
            });
        }
        let from = self
            .content
            .airport(&origin.to_ascii_uppercase())
            .ok_or_else(|| Rejection::UnknownAirport {
                code: origin.to_string(),
            })?;
        let to = self
            .content
            .airport(&destination.to_ascii_uppercase())
            .ok_or_else(|| Rejection::UnknownAirport {
                code: destination.to_string(),
            })?;

        // Both ends have to have room. Refused rather than silently capped:
        // a player who asked for four round trips and got two would find out
        // from the revenue, which is the wrong way to learn about an apron.
        let origin_id = AirportId::new(&from.code);
        let destination_id = AirportId::new(&to.code);
        if let Some((airport, needed, available)) = crate::slots::blocking_airport(
            &self.world,
            &self.content,
            origin_id,
            destination_id,
            daily_frequency,
            None,
        ) {
            return Err(Rejection::NoSlots {
                airport: airport.to_string(),
                needed,
                available,
            });
        }

        let route = Route {
            origin: origin_id,
            destination: destination_id,
            distance_km: distance_km(from, to),
            price: Money::from_f64(price),
            daily_frequency,
            active: true,
            flights_today: 0,
            departures_planned_today: 0,
            pax_pool: 0,
            pax_carried_today: 0,
        };
        self.world.routes.insert(route);
        self.replan_market();
        Ok(())
    }

    fn lease_gates(&mut self, airport: &str, count: u32) -> Result<(), Rejection> {
        if count == 0 {
            return Err(Rejection::OutOfRange {
                what: "count".into(),
            });
        }
        let def = self
            .content
            .airport(&airport.to_ascii_uppercase())
            .ok_or_else(|| Rejection::UnknownAirport {
                code: airport.to_string(),
            })?;
        let catchment = def.catchment;
        let id = AirportId::new(&def.code);
        let code = def.code.clone();

        let available = crate::slots::leasable_gates(
            &self.world,
            &self.content,
            crate::slots::Holder::Player,
            id,
        );
        if count > available {
            return Err(Rejection::NoGatesAvailable {
                airport: code,
                available,
            });
        }

        let cost = Money::from_f64(self.content.economy.gates.setup_cost(catchment) * count as f64);
        if cost > self.world.airline.cash {
            return Err(Rejection::InsufficientFunds {
                needed: cost.units(),
                available: self.world.airline.cash.units(),
            });
        }
        self.world.airline.cash -= cost;
        self.world.today.gate_cost += cost;
        *self.world.airline.gates.entry(id).or_insert(0) += count;
        Ok(())
    }

    fn release_gates(&mut self, airport: &str, count: u32) -> Result<(), Rejection> {
        if count == 0 {
            return Err(Rejection::OutOfRange {
                what: "count".into(),
            });
        }
        let def = self
            .content
            .airport(&airport.to_ascii_uppercase())
            .ok_or_else(|| Rejection::UnknownAirport {
                code: airport.to_string(),
            })?;
        let id = AirportId::new(&def.code);
        let held = self.world.airline.gates.get(&id).copied().unwrap_or(0);
        if count > held {
            return Err(Rejection::NotThatManyGates {
                airport: def.code.clone(),
                held,
            });
        }
        // No refund. Giving a gate back stops the lease and nothing more,
        // which is what makes taking one on a commitment rather than a
        // reversible click.
        if held == count {
            self.world.airline.gates.remove(&id);
        } else {
            self.world.airline.gates.insert(id, held - count);
        }
        Ok(())
    }

    fn build_hangar(&mut self, airport: &str, bays: u32) -> Result<(), Rejection> {
        if bays == 0 {
            return Err(Rejection::OutOfRange {
                what: "bays".into(),
            });
        }
        let def = self
            .content
            .airport(&airport.to_ascii_uppercase())
            .ok_or_else(|| Rejection::UnknownAirport {
                code: airport.to_string(),
            })?;
        let catchment = def.catchment;
        let id = AirportId::new(&def.code);
        let code = def.code.clone();

        let available = crate::hangars::buildable(&self.world, &self.content, id);
        if bays > available {
            return Err(Rejection::NoHangarSpace {
                airport: code,
                available,
            });
        }

        let cost =
            Money::from_f64(self.content.economy.hangars.build_cost(catchment) * bays as f64);
        if cost > self.world.airline.cash {
            return Err(Rejection::InsufficientFunds {
                needed: cost.units(),
                available: self.world.airline.cash.units(),
            });
        }
        self.world.airline.cash -= cost;
        self.world.today.hangar_cost += cost;
        *self.world.airline.hangars.entry(id).or_insert(0) += bays;
        Ok(())
    }

    fn close_hangar(&mut self, airport: &str, bays: u32) -> Result<(), Rejection> {
        if bays == 0 {
            return Err(Rejection::OutOfRange {
                what: "bays".into(),
            });
        }
        let def = self
            .content
            .airport(&airport.to_ascii_uppercase())
            .ok_or_else(|| Rejection::UnknownAirport {
                code: airport.to_string(),
            })?;
        let id = AirportId::new(&def.code);
        let held = crate::hangars::bays(&self.world, id);
        // Only the empty bays can go. Closing one with an aircraft in it would
        // either strand the work or finish it for free, and neither is honest.
        let closable = crate::hangars::free_bays(&self.world, id);
        if bays > closable {
            return Err(Rejection::NotThatManyBays {
                airport: def.code.clone(),
                held: closable,
            });
        }
        // Nothing is refunded, for the same reason a gate is not: the money
        // went into a building.
        if held == bays {
            self.world.airline.hangars.remove(&id);
        } else {
            self.world.airline.hangars.insert(id, held - bays);
        }
        Ok(())
    }

    /// Books a shop visit and takes the aircraft out of service for it.
    fn send_to_shop(&mut self, id: AircraftId, quoted: crate::hangars::Visit) {
        self.world.airline.cash -= quoted.cost;
        self.world.today.maintenance_cost += quoted.cost;
        self.world.aircraft[id].status = AircraftStatus::Maintenance {
            minutes_remaining: quoted.minutes,
            in_house: quoted.in_house,
        };
    }

    fn hire_staff(&mut self, role: &str, count: u32) -> Result<(), Rejection> {
        let role =
            sim_econ::staff::Role::from_label(role).ok_or_else(|| Rejection::UnknownRole {
                role: role.to_string(),
            })?;
        if count == 0 {
            return Err(Rejection::OutOfRange {
                what: "count".into(),
            });
        }
        let cost = crate::staff::recruitment_cost(role, count, &self.content);
        if cost > self.world.airline.cash {
            return Err(Rejection::InsufficientFunds {
                needed: cost.units(),
                available: self.world.airline.cash.units(),
            });
        }
        self.world.airline.cash -= cost;
        // Recruitment is a cost of employing people, so it goes on the same
        // line their salaries do rather than inventing a category for it.
        self.world.today.staff_cost += cost;
        let now = self.world.airline.staff.of(role);
        self.world.airline.staff.set(role, now + count);
        Ok(())
    }

    fn fire_staff(&mut self, role: &str, count: u32) -> Result<(), Rejection> {
        let role =
            sim_econ::staff::Role::from_label(role).ok_or_else(|| Rejection::UnknownRole {
                role: role.to_string(),
            })?;
        let employed = self.world.airline.staff.of(role);
        if count == 0 {
            return Err(Rejection::OutOfRange {
                what: "count".into(),
            });
        }
        if count > employed {
            return Err(Rejection::NotThatManyEmployed { employed, count });
        }
        // Severance is charged even when the airline cannot afford it: the
        // obligation does not go away because the balance is low, and letting
        // it push the airline negative is the honest outcome.
        let cost = crate::staff::severance_cost(role, count, &self.content);
        self.world.airline.cash -= cost;
        self.world.today.staff_cost += cost;
        self.world.airline.staff.set(role, employed - count);
        Ok(())
    }

    fn buy_aircraft(&mut self, type_id: &str) -> Result<(), Rejection> {
        let aircraft_type = self
            .content
            .aircraft_type(type_id)
            .ok_or_else(|| Rejection::UnknownAircraftType {
                type_id: type_id.to_string(),
            })?
            .clone();
        let price = Money::from_f64(aircraft_type.price);
        if self.world.airline.cash < price {
            return Err(Rejection::InsufficientFunds {
                needed: price.units(),
                available: self.world.airline.cash.units(),
            });
        }
        self.world.airline.cash -= price;
        self.world.today.aircraft_bought += price;

        let base = self.world.airline.home_base;
        let serial = self.world.aircraft.len() + 1;
        self.world.aircraft.insert(Aircraft {
            registration: format!("D-A{:03}", serial),
            type_id: aircraft_type.id.clone(),
            seats: aircraft_type.seats,
            cruise_kmh: aircraft_type.cruise_kmh,
            fuel_per_km: aircraft_type.fuel_per_km,
            condition: 100.0,
            location: base,
            status: AircraftStatus::Idle,
            route: None,
            charter: None,
            // Recrewed straight after, once it is in the fleet.
            crewed: false,
        });
        Ok(())
    }

    // ---- the tick loop ---------------------------------------------------

    /// Advances the world by `minutes`, crossing midnight as often as needed.
    /// Callers never have to care whether their step lands inside a day.
    pub fn tick(&mut self, minutes: u32, events: &mut Vec<Event>) {
        let mut remaining = minutes;
        while remaining > 0 {
            let until_midnight = self.world.time.minutes_until_next_day();
            let step = remaining.min(until_midnight);
            for _ in 0..step {
                // The clock moves inside the loop, not after it: departures
                // are gated on the time of day, so a batched tick has to walk
                // past 06:00 the same way a minute-by-minute one does.
                self.tick_one_minute(events);
                self.world.time = self.world.time.advanced_by(1);
            }
            remaining -= step;
            if step == until_midnight {
                self.end_day(events);
                self.begin_day();
            }
        }
    }

    fn tick_one_minute(&mut self, events: &mut Vec<Event>) {
        self.advance_aircraft_timers(events);
        self.dispatch_departures(events);
    }

    fn advance_aircraft_timers(&mut self, events: &mut Vec<Event>) {
        let ids: Vec<AircraftId> = self.world.aircraft.keys().collect();
        for id in ids {
            let status = self.world.aircraft[id].status;
            let next = match status {
                AircraftStatus::Idle => continue,
                AircraftStatus::InFlight {
                    minutes_remaining,
                    total_minutes,
                    from,
                    to,
                } => {
                    if minutes_remaining > 1 {
                        AircraftStatus::InFlight {
                            minutes_remaining: minutes_remaining - 1,
                            total_minutes,
                            from,
                            to,
                        }
                    } else {
                        self.complete_flight(id, events);
                        continue;
                    }
                }
                AircraftStatus::Turnaround { minutes_remaining }
                | AircraftStatus::Maintenance {
                    minutes_remaining, ..
                } => {
                    if minutes_remaining > 1 {
                        match status {
                            AircraftStatus::Turnaround { .. } => AircraftStatus::Turnaround {
                                minutes_remaining: minutes_remaining - 1,
                            },
                            AircraftStatus::Maintenance { in_house, .. } => {
                                AircraftStatus::Maintenance {
                                    minutes_remaining: minutes_remaining - 1,
                                    in_house,
                                }
                            }
                            _ => status,
                        }
                    } else {
                        if matches!(status, AircraftStatus::Maintenance { .. }) {
                            self.world.aircraft[id].condition = 100.0;
                        }
                        AircraftStatus::Idle
                    }
                }
            };
            self.world.aircraft[id].status = next;
        }
    }

    /// Called on the minute a flight lands: books the revenue, moves the
    /// aircraft and starts its turnaround.
    fn complete_flight(&mut self, id: AircraftId, events: &mut Vec<Event>) {
        if let Some(charter_id) = self.world.aircraft[id].charter {
            self.complete_charter_leg(id, charter_id, events);
            return;
        }
        let Some(route_id) = self.world.aircraft[id].route else {
            self.world.aircraft[id].status = AircraftStatus::Idle;
            return;
        };
        let Some(route) = self.world.routes.get(route_id) else {
            self.world.aircraft[id].status = AircraftStatus::Idle;
            return;
        };
        let route_price = route.price;
        let distance = route.distance_km;
        let origin = route.origin;
        let destination = route.destination;

        let aircraft = &self.world.aircraft[id];
        let seats = aircraft.seats;
        let type_id = aircraft.type_id.clone();
        let registration = aircraft.registration.clone();

        // The load is drawn here rather than at departure, so a flight that
        // never lands earns nothing and carries nobody.
        let pax = self.pax_for_departure(route_id, seats);
        let revenue = route_price * pax as i64;

        let turnaround_base = self
            .content
            .aircraft_type(&type_id)
            .map(|t| t.turnaround_min)
            .unwrap_or(45);
        let load_factor = if seats == 0 {
            0.0
        } else {
            pax as f32 / seats as f32
        };

        self.world.airline.cash += revenue;
        self.world.today.revenue += revenue;
        self.world.today.passengers += pax;
        self.world.today.seats_offered += seats;
        self.world.today.flights_completed += 1;

        let landed_at = if self.world.aircraft[id].location == origin {
            destination
        } else {
            origin
        };

        // The passenger charge is only computable now: the load is drawn on
        // arrival, so it is billed by the airport the flight landed at. Over a
        // round trip both ends collect from both directions.
        let pax_fee = self
            .content
            .airport(landed_at.as_str())
            .map(|airport| sim_econ::passenger_fee(pax, airport.passenger_fee))
            .unwrap_or(0.0);
        let pax_fee = Money::from_f64(pax_fee);
        self.world.airline.cash -= pax_fee;
        self.world.today.airport_fees += pax_fee;

        let aircraft = &mut self.world.aircraft[id];
        aircraft.location = landed_at;
        // Technicians earn their salary here: a full roster keeps part of the
        // wear off, an empty one none of it.
        let relief = crate::staff::condition_relief(&self.world, &self.content);
        let aircraft = &mut self.world.aircraft[id];
        aircraft.condition =
            (aircraft.condition - sim_ops::condition_loss(distance) * (1.0 - relief)).max(0.0);
        aircraft.status = AircraftStatus::Turnaround {
            minutes_remaining: sim_ops::turnaround_minutes(turnaround_base, load_factor),
        };

        events.push(Event::FlightArrived {
            aircraft_id: encode(id),
            registration,
            destination: landed_at.to_string(),
            revenue: revenue.units(),
        });
    }

    /// Draws this departure's share of the route's daily passenger pool.
    fn pax_for_departure(&mut self, route_id: RouteId, seats: u32) -> u32 {
        let route = &self.world.routes[route_id];
        let remaining_departures = route
            .departures_planned_today
            .saturating_sub(route.flights_today)
            .max(1);
        let fair_share = route.pax_pool / remaining_departures;

        // A little noise so two identical flights do not look copy-pasted in
        // the ticker; it is drawn from the seeded demand stream, so replays
        // still match.
        let jitter = self.world.rngs.gen_range_f32(Stream::Demand, 0.92, 1.08);
        let pax = ((fair_share as f32 * jitter).round() as u32).min(seats);
        let route = &mut self.world.routes[route_id];
        let pax = pax.min(route.pax_pool);
        route.pax_pool -= pax;
        route.pax_carried_today += pax;
        route.flights_today += 1;
        pax
    }

    /// Sends an aircraft out on its charter, or home again.
    ///
    /// Which leg it is comes from where the aircraft is standing rather than
    /// from a counter: at the origin with the group still to carry it flies
    /// out, at the destination it flies back. One less piece of state to keep
    /// in step with reality.
    fn dispatch_charter(
        &mut self,
        id: AircraftId,
        charter_id: crate::ids::CharterId,
        events: &mut Vec<Event>,
    ) {
        let Some(charter) = self.world.charters.get(charter_id).cloned() else {
            self.world.aircraft[id].charter = None;
            return;
        };
        let crate::world::CharterState::Accepted { delivered, .. } = charter.state else {
            return;
        };
        let here = self.world.aircraft[id].location;
        if self.disrupted_away(charter.origin, charter.destination) {
            return;
        }
        let to = if !delivered && here == charter.origin {
            charter.destination
        } else if delivered && here == charter.destination {
            charter.origin
        } else {
            return;
        };

        let (Some(from_airport), Some(to_airport)) = (
            self.content.airport(here.as_str()),
            self.content.airport(to.as_str()),
        ) else {
            return;
        };
        let aircraft = &self.world.aircraft[id];
        let Some(aircraft_type) = self.content.aircraft_type(&aircraft.type_id).cloned() else {
            return;
        };
        if sim_ops::check_leg(
            &aircraft_type,
            aircraft.condition,
            charter.distance_km,
            from_airport,
            to_airport,
        )
        .is_err()
        {
            // Worn out or otherwise unable: the job simply is not flown, and
            // the deadline will take the penalty. Reporting it here would
            // repeat the complaint every minute of the day.
            return;
        }

        let fee = sim_econ::movement_fee(aircraft_type.mtow_t, from_airport.movement_fee_per_tonne);
        let litres = sim_econ::fuel::litres(charter.distance_km, aircraft.fuel_per_km);
        let fuel = crate::fuel::cost_of(&self.world, litres);
        let crew = sim_econ::crew_cost(
            charter.distance_km,
            aircraft.cruise_kmh,
            self.content.economy.crew_cost_per_block_hour,
        );
        let minutes = sim_ops::leg_minutes(charter.distance_km, aircraft.cruise_kmh);
        let registration = aircraft.registration.clone();
        let seats = aircraft.seats;

        let fee = Money::from_f64(fee);
        let fuel = Money::from_f64(fuel);
        let crew = Money::from_f64(crew);
        self.world.airline.cash -= fee + fuel + crew;
        self.world.today.airport_fees += fee;
        self.world.today.fuel_cost += fuel;
        self.world.today.fuel_litres += litres;
        self.world.today.crew_cost += crew;
        self.world.aircraft[id].status = AircraftStatus::InFlight {
            minutes_remaining: minutes,
            total_minutes: minutes,
            from: here,
            to,
        };
        events.push(Event::FlightDeparted {
            aircraft_id: encode(id),
            registration,
            origin: here.to_string(),
            destination: to.to_string(),
            passengers: charter.passengers,
            seats,
        });
    }

    /// Lands a charter leg: carries the group, and pays on the way home.
    fn complete_charter_leg(
        &mut self,
        id: AircraftId,
        charter_id: crate::ids::CharterId,
        events: &mut Vec<Event>,
    ) {
        let Some(charter) = self.world.charters.get(charter_id).cloned() else {
            self.world.aircraft[id].charter = None;
            self.world.aircraft[id].status = AircraftStatus::Idle;
            return;
        };
        let landed_at = if self.world.aircraft[id].location == charter.origin {
            charter.destination
        } else {
            charter.origin
        };

        let pax = charter.passengers;
        let pax_fee = Money::from_f64(
            self.content
                .airport(landed_at.as_str())
                .map(|airport| sim_econ::passenger_fee(pax, airport.passenger_fee))
                .unwrap_or(0.0),
        );
        self.world.airline.cash -= pax_fee;
        self.world.today.airport_fees += pax_fee;
        self.world.today.passengers += pax;
        self.world.today.seats_offered += self.world.aircraft[id].seats;
        self.world.today.flights_completed += 1;

        let relief = crate::staff::condition_relief(&self.world, &self.content);
        let turnaround = self
            .content
            .aircraft_type(&self.world.aircraft[id].type_id)
            .map(|t| t.turnaround_min)
            .unwrap_or(45);
        let load = if self.world.aircraft[id].seats == 0 {
            0.0
        } else {
            pax as f32 / self.world.aircraft[id].seats as f32
        };
        let aircraft = &mut self.world.aircraft[id];
        aircraft.location = landed_at;
        aircraft.condition = (aircraft.condition
            - sim_ops::condition_loss(charter.distance_km) * (1.0 - relief))
            .max(0.0);
        aircraft.status = AircraftStatus::Turnaround {
            minutes_remaining: sim_ops::turnaround_minutes(turnaround, load),
        };
        let registration = aircraft.registration.clone();

        let outbound = landed_at == charter.destination;
        let mut paid = Money::ZERO;
        if outbound {
            self.world.charters[charter_id].state = crate::world::CharterState::Accepted {
                aircraft: id,
                delivered: true,
            };
        } else {
            // Home again with the job done. The fee lands in revenue like any
            // other takings, and in `charter_revenue` as a memo so the finance
            // screen can separate work from schedule without counting it twice.
            paid = charter.fee;
            self.world.airline.cash += paid;
            self.world.today.revenue += paid;
            self.world.today.charter_revenue += paid;
            self.world.charters.remove(charter_id);
            self.world.aircraft[id].charter = None;
        }

        events.push(Event::FlightArrived {
            aircraft_id: encode(id),
            registration,
            destination: landed_at.to_string(),
            revenue: paid.units(),
        });
    }

    /// Whether this departure is one of the ones a disruption takes out.
    ///
    /// Drawn from the weather stream, which is what it was always for, so
    /// adding incidents did not move any other sequence in the game.
    fn disrupted_away(&mut self, origin: AirportId, destination: AirportId) -> bool {
        if !crate::incidents::disrupted(&self.world, origin)
            && !crate::incidents::disrupted(&self.world, destination)
        {
            return false;
        }
        let survives = crate::incidents::capacity_factor(&self.world, origin)
            * crate::incidents::capacity_factor(&self.world, destination);
        self.world.rngs.gen_range_f32(Stream::Weather, 0.0, 1.0) >= survives
    }

    fn dispatch_departures(&mut self, events: &mut Vec<Event>) {
        let minute = self.world.time.minute_of_day();
        if !(FIRST_DEPARTURE_MINUTE..=LAST_DEPARTURE_MINUTE).contains(&minute) {
            return;
        }

        let ids: Vec<AircraftId> = self.world.aircraft.keys().collect();
        for id in ids {
            if !matches!(self.world.aircraft[id].status, AircraftStatus::Idle) {
                continue;
            }
            // No crew, no departure. A hard stop rather than a penalty: an
            // aircraft without a rostered crew does not fly, and the payroll
            // is what the player pays to keep that from happening.
            if !self.world.aircraft[id].crewed {
                continue;
            }
            // A charter is flown by the same machinery as a schedule, in the
            // same slots, at the same costs - it just has no route behind it.
            if let Some(charter_id) = self.world.aircraft[id].charter {
                self.dispatch_charter(id, charter_id, events);
                continue;
            }
            let Some(route_id) = self.world.aircraft[id].route else {
                continue;
            };
            let Some(route) = self.world.routes.get(route_id) else {
                continue;
            };
            if !route.active || route.flights_today >= route.departures_planned_today {
                continue;
            }

            let (origin, destination, distance) =
                (route.origin, route.destination, route.distance_km);
            // Weather, ash, a strike on the ramp: a share of the movements at
            // a disrupted airport simply do not happen, and which ones is a
            // draw rather than a rule. Both ends count - a flight needs an
            // airport at each of them.
            if self.disrupted_away(origin, destination) {
                continue;
            }
            let aircraft = &self.world.aircraft[id];
            // An aircraft parked somewhere off its route has to be moved by
            // hand; silently teleporting it would hide a real planning mistake.
            if aircraft.location != origin && aircraft.location != destination {
                continue;
            }

            let Some(aircraft_type) = self.content.aircraft_type(&aircraft.type_id).cloned() else {
                continue;
            };
            let (Some(from), Some(to)) = (
                self.content.airport(origin.as_str()),
                self.content.airport(destination.as_str()),
            ) else {
                continue;
            };

            if let Err(blocker) =
                sim_ops::check_leg(&aircraft_type, aircraft.condition, distance, from, to)
            {
                events.push(Event::AircraftGrounded {
                    aircraft_id: encode(id),
                    registration: aircraft.registration.clone(),
                    reason: match blocker {
                        LegBlocker::OutOfRange => "route is beyond the aircraft's range".into(),
                        LegBlocker::ConditionTooLow => {
                            "condition too low, maintenance required".into()
                        }
                        LegBlocker::RunwayTooShort {
                            needed_m,
                            available_m,
                        } => {
                            format!("runway too short: needs {needed_m} m, has {available_m} m")
                        }
                    },
                });
                // Unassign so the same complaint is not emitted every minute
                // for the rest of the day.
                self.world.aircraft[id].route = None;
                continue;
            }

            let fee = sim_econ::movement_fee(aircraft_type.mtow_t, from.movement_fee_per_tonne);
            // What this leg burns, and what those litres actually cost this
            // airline today: contracted fuel first, the market for the rest.
            let litres = sim_econ::fuel::litres(distance, aircraft.fuel_per_km);
            let fuel = crate::fuel::cost_of(&self.world, litres);
            let crew = sim_econ::crew_cost(
                distance,
                aircraft.cruise_kmh,
                self.content.economy.crew_cost_per_block_hour,
            );

            let flight_minutes = sim_ops::leg_minutes(distance, aircraft.cruise_kmh);
            let seats = aircraft.seats;
            let registration = aircraft.registration.clone();
            let heading_to = if aircraft.location == origin {
                destination
            } else {
                origin
            };

            // Round each line the same way it is booked, then take the sum of
            // those. Rounding the total instead left cash and the ledger
            // disagreeing by up to a cent per departure - invisible for a day,
            // a few euros over a month, and exactly the kind of drift a
            // finance screen is supposed to make impossible.
            let fee = Money::from_f64(fee);
            let fuel = Money::from_f64(fuel);
            let crew = Money::from_f64(crew);
            self.world.airline.cash -= fee + fuel + crew;
            self.world.today.airport_fees += fee;
            self.world.today.fuel_cost += fuel;
            self.world.today.fuel_litres += litres;
            self.world.today.crew_cost += crew;
            self.world.aircraft[id].status = AircraftStatus::InFlight {
                minutes_remaining: flight_minutes,
                total_minutes: flight_minutes,
                from: self.world.aircraft[id].location,
                to: heading_to,
            };

            events.push(Event::FlightDeparted {
                aircraft_id: encode(id),
                registration,
                origin: self.world.aircraft[id].location.to_string(),
                destination: heading_to.to_string(),
                passengers: 0,
                seats,
            });
        }
    }

    // ---- day boundaries --------------------------------------------------

    fn begin_day(&mut self) {
        self.world.today = DayLedger::default();
        for (_, route) in self.world.routes.iter_mut() {
            route.flights_today = 0;
            route.pax_carried_today = 0;
        }
        // Rivals decide before the market opens, so a route opened today is
        // contested today rather than a day late.
        crate::market::review_competitors(&mut self.world, &self.content);
        // One allocation across every airline on every city pair. This
        // replaces the old per-route call: the player's share now depends on
        // who else is flying, which is the whole point of having rivals.
        crate::market::allocate_day(&mut self.world, &self.content);
    }

    /// Recomputes the market after anything that changes what the airline is
    /// offering. Cheap enough to run on every command: the work is one
    /// allocation per contested city pair, not per aircraft.
    fn replan_market(&mut self) {
        crate::market::allocate_day(&mut self.world, &self.content);
    }

    /// Sets the roster to exactly what the airline needs, free of charge.
    /// Only for opening a campaign - everywhere else, people are hired.
    fn staff_to_requirement(&mut self) {
        crate::staff::hire_to_requirement(&mut self.world, &self.content);
        crate::staff::recrew(&mut self.world, &self.content);
    }

    fn end_day(&mut self, events: &mut Vec<Event>) {
        // Standing maintenance: an aircraft costs money simply by existing,
        // which is what makes an idle fleet a real mistake.
        let rate = self.content.economy.daily_maintenance_rate;
        let mut upkeep = Money::ZERO;
        for (_, aircraft) in self.world.aircraft.iter() {
            if let Some(t) = self.content.aircraft_type(&aircraft.type_id) {
                upkeep += Money::from_f64(t.price * rate);
            }
        }
        self.world.airline.cash -= upkeep;
        self.world.today.maintenance_cost += upkeep;

        // Gate leases, owed on the same terms as wages: the room is held
        // whether it was used today or not.
        let gates = crate::slots::daily_gate_cost(&self.world, &self.content);
        self.world.airline.cash -= gates;
        self.world.today.gate_cost += gates;

        // Hangar bays, on the same terms again: a building is owed for whether
        // an aircraft was wheeled into it today or not.
        let hangars = crate::hangars::daily_upkeep(&self.world, &self.content);
        self.world.airline.cash -= hangars;
        self.world.today.hangar_cost += hangars;

        // What a base is actually for: an aircraft standing at one, worn past
        // the threshold, goes in without being asked. Only if the airline can
        // pay for it - a base does not run up debt on its own.
        for id in crate::hangars::due(&self.world, &self.content) {
            let quoted = crate::hangars::visit(&self.world, &self.content, id);
            if quoted.cost <= self.world.airline.cash {
                self.send_to_shop(id, quoted);
            }
        }

        // What the world does, before the board is drawn: a closure today is
        // part of tomorrow's decision, not a surprise after it.
        let (began, ended) = crate::incidents::end_day(&mut self.world, &self.content);
        for incident in began {
            events.push(Event::IncidentBegan {
                incident: format!("{:?}", incident.kind),
                where_: crate::incidents::describe_where(&incident),
                severity: incident.severity,
                days: incident.until_day.saturating_sub(incident.started_day),
            });
        }
        for incident in ended {
            events.push(Event::IncidentEnded {
                incident: format!("{:?}", incident.kind),
                where_: crate::incidents::describe_where(&incident),
            });
        }

        // The charter board: new work, and the penalty for anything accepted
        // and not delivered in time.
        let missed = crate::charter::end_day(&mut self.world, &self.content);
        self.world.today.charter_penalty += missed;

        // Fuel that was contracted and not burned. Owed like the rest of the
        // standing costs, and on the fuel line where it belongs: it is fuel,
        // bought and poured away.
        let wasted = crate::fuel::end_day(&mut self.world, &self.content);
        self.world.today.fuel_cost += wasted;

        // Advertising, on the same terms again - and this one buys nothing at
        // all except the chance of being thought of.
        let marketing = crate::marketing::spend_day(&mut self.world, &self.content);
        self.world.today.marketing_cost += marketing;

        // Salaries. Owed whether anything flew or not - that is the whole
        // point of the line, and the reason an idle fleet is now expensive
        // rather than merely unproductive.
        let payroll = crate::staff::daily_payroll(&self.world, &self.content);
        self.world.airline.cash -= payroll;
        self.world.today.staff_cost += payroll;

        // Debt is serviced before the day closes, so a payment the airline
        // cannot make shows up as the negative balance it is.
        let servicing = crate::credit::service(&mut self.world.airline.loans);
        self.world.airline.cash -= servicing.interest + servicing.principal;
        self.world.today.interest_paid += servicing.interest;
        self.world.today.principal_repaid += servicing.principal;

        crate::market::settle_competitors(&mut self.world, &self.content);

        // Reputation drifts toward the load factor achieved: full aircraft
        // mean the network is serving demand well. Being short of ground staff
        // pulls that target down - queues and mishandled bags are what a
        // passenger actually experiences, so it belongs here and not on
        // dispatch.
        let load = self.world.today.load_factor();
        let penalty = crate::staff::ground_reputation_penalty(&self.world, &self.content);
        let target = ((load * 100.0) - penalty).clamp(5.0, 95.0);
        self.world.airline.reputation += (target - self.world.airline.reputation) * 0.02;

        let ledger = self.world.today.clone();
        events.push(Event::DayEnded {
            day: self.world.time.day().saturating_sub(1),
            revenue: ledger.revenue.units(),
            expenses: ledger.expenses().units(),
            profit: ledger.profit().units(),
            passengers: ledger.passengers,
            load_factor: ledger.load_factor(),
            flights: ledger.flights_completed,
        });
        if self.world.airline.cash.is_negative() {
            events.push(Event::CashCritical {
                cash: self.world.airline.cash.units(),
            });
        }

        self.world.history.push(ledger);
        if self.world.history.len() > HISTORY_DAYS {
            let excess = self.world.history.len() - HISTORY_DAYS;
            self.world.history.drain(0..excess);
        }
    }
}

/// Builds a campaign with a starter fleet and no routes — the state a new
/// game begins in.
pub fn new_campaign(
    airline_name: &str,
    home_base: &str,
    start_date: Date,
    seed: u64,
    content: Content,
) -> Result<Sim, Rejection> {
    let base = content
        .airport(&home_base.to_ascii_uppercase())
        .ok_or_else(|| Rejection::UnknownAirport {
            code: home_base.to_string(),
        })?;
    let mut world = World::new(
        airline_name.to_string(),
        AirportId::new(&base.code),
        start_date,
        seed,
    );
    // The market opens where content says and walks from there.
    world.fuel.spot = content.economy.fuel_price_per_litre;
    world.fuel.history.push(world.fuel.spot);
    world.competitors = crate::market::seed_competitors(&content);
    crate::market::build_initial_networks(&mut world, &content);
    let mut sim = Sim::new(world, content);
    // One regional jet. The second is the player's first real decision: pay
    // outright, borrow against the first, or run one route properly. Two of
    // them plus 120 M in the bank left nothing to decide.
    sim.dispatch(
        Command::BuyAircraft {
            type_id: "rj-70".into(),
        },
        &mut Vec::new(),
    )?;
    // Open correctly staffed. Making the player discover the roster before
    // anything can take off would be a puzzle, not a decision.
    sim.staff_to_requirement();
    Ok(sim)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::MINUTES_PER_DAY;

    fn campaign() -> Sim {
        new_campaign(
            "Test Air",
            "EDDF",
            Date {
                year: 2000,
                month: 6,
                day: 1,
            },
            7,
            Content::embedded().unwrap(),
        )
        .expect("campaign starts")
    }

    fn ids(sim: &Sim) -> (String, String) {
        let snap = sim.snapshot();
        (snap.aircraft[0].id.clone(), snap.routes[0].id.clone())
    }

    #[test]
    fn a_new_campaign_has_a_fleet_and_cash() {
        let sim = campaign();
        let snap = sim.snapshot();
        assert_eq!(snap.aircraft.len(), 1, "a campaign opens with one aircraft");
        assert!(snap.cash > 0.0);
        assert_eq!(snap.routes.len(), 0);
    }

    #[test]
    fn opening_a_route_computes_its_distance() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 95.0,
            daily_frequency: 3,
        });
        let route = &sim.snapshot().routes[0];
        // Frankfurt to Hamburg is about 400 km.
        assert!(
            (380.0..430.0).contains(&route.distance_km),
            "got {}",
            route.distance_km
        );
    }

    #[test]
    fn a_route_to_itself_is_rejected() {
        let mut sim = campaign();
        let events = sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "eddf".into(),
            price: 95.0,
            daily_frequency: 1,
        });
        assert!(matches!(
            events.as_slice(),
            [Event::CommandRejected {
                reason: Rejection::DegenerateRoute
            }]
        ));
    }

    #[test]
    fn an_unknown_airport_is_rejected() {
        let mut sim = campaign();
        let events = sim.apply(Command::OpenRoute {
            origin: "ZZZZ".into(),
            destination: "EDDH".into(),
            price: 95.0,
            daily_frequency: 1,
        });
        assert!(matches!(
            events.as_slice(),
            [Event::CommandRejected {
                reason: Rejection::UnknownAirport { .. }
            }]
        ));
    }

    #[test]
    fn a_flown_day_produces_flights_and_revenue() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 95.0,
            daily_frequency: 3,
        });
        let (aircraft, route) = ids(&sim);
        sim.apply(Command::AssignAircraft {
            aircraft_id: aircraft,
            route_id: route,
        });

        let events = sim.apply(Command::SkipDay);
        let snap = sim.snapshot();

        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::FlightArrived { .. })),
            "expected arrivals, got {events:?}"
        );
        assert!(events.iter().any(|e| matches!(e, Event::DayEnded { .. })));
        // The day just ended, so the running ledger has been reset; the day
        // that was flown is in history.
        let flown = sim.world().history.last().expect("a day in history");
        assert!(flown.flights_completed > 0, "no flights completed");
        assert!(flown.revenue > Money::ZERO, "no revenue booked");
        assert!(flown.load_factor() > 0.0);
        assert_eq!(snap.day, 1);
    }

    #[test]
    fn an_unassigned_fleet_only_burns_money() {
        let mut sim = campaign();
        let before = sim.snapshot().cash;
        sim.apply(Command::SkipDay);
        let after = sim.snapshot().cash;
        assert!(
            after < before,
            "idle fleet should cost upkeep: {before} -> {after}"
        );
    }

    #[test]
    fn buying_beyond_the_balance_is_rejected() {
        let mut sim = campaign();
        let mut last = Vec::new();
        for _ in 0..20 {
            last = sim.apply(Command::BuyAircraft {
                type_id: "wb-380".into(),
            });
        }
        assert!(matches!(
            last.as_slice(),
            [Event::CommandRejected {
                reason: Rejection::InsufficientFunds { .. }
            }]
        ));
        assert!(
            sim.snapshot().cash >= 0.0,
            "cash must never go negative on a purchase"
        );
    }

    #[test]
    fn ticking_across_midnight_advances_exactly_one_day() {
        let mut sim = campaign();
        sim.apply(Command::Tick {
            minutes: MINUTES_PER_DAY + 60,
        });
        let snap = sim.snapshot();
        assert_eq!(snap.day, 1);
        assert_eq!(snap.minute_of_day, 60);
    }

    #[test]
    fn many_small_ticks_match_one_large_tick() {
        let build = || {
            let mut sim = campaign();
            sim.apply(Command::OpenRoute {
                origin: "EDDF".into(),
                destination: "EDDH".into(),
                price: 95.0,
                daily_frequency: 3,
            });
            let (aircraft, route) = ids(&sim);
            sim.apply(Command::AssignAircraft {
                aircraft_id: aircraft,
                route_id: route,
            });
            sim
        };

        let mut coarse = build();
        coarse.apply(Command::Tick {
            minutes: MINUTES_PER_DAY,
        });

        let mut fine = build();
        for _ in 0..(MINUTES_PER_DAY / 15) {
            fine.apply(Command::Tick { minutes: 15 });
        }

        assert_eq!(coarse.snapshot().cash, fine.snapshot().cash);
        assert_eq!(
            coarse.world().history.last().unwrap().passengers,
            fine.world().history.last().unwrap().passengers
        );
    }

    #[test]
    fn closing_a_route_releases_its_aircraft() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 95.0,
            daily_frequency: 2,
        });
        let (aircraft, route) = ids(&sim);
        sim.apply(Command::AssignAircraft {
            aircraft_id: aircraft.clone(),
            route_id: route.clone(),
        });
        sim.apply(Command::CloseRoute { route_id: route });

        let snap = sim.snapshot();
        assert!(snap.routes.is_empty());
        assert!(
            snap.aircraft.iter().all(|a| a.route_id.is_none()),
            "aircraft still points at a dead route"
        );
    }

    #[test]
    fn a_route_beyond_range_grounds_the_aircraft() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "RJTT".into(), // Tokyo: far beyond a narrow-body
            price: 900.0,
            daily_frequency: 1,
        });
        let (aircraft, route) = ids(&sim);
        sim.apply(Command::AssignAircraft {
            aircraft_id: aircraft,
            route_id: route,
        });
        let events = sim.apply(Command::SkipDay);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::AircraftGrounded { .. })),
            "expected a grounding, got {events:?}"
        );
    }

    /// The live map draws aircraft from these three fields, so they have to
    /// describe a real leg that advances monotonically and lands at the far end.
    #[test]
    fn a_flight_reports_a_position_along_its_leg() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EDDH".into(),
            price: 95.0,
            daily_frequency: 3,
        });
        let (aircraft, route) = ids(&sim);
        sim.apply(Command::AssignAircraft {
            aircraft_id: aircraft.clone(),
            route_id: route,
        });

        // Get airborne: departures only start at 06:00.
        let mut progress = Vec::new();
        for _ in 0..(7 * 60) {
            sim.apply(Command::Tick { minutes: 1 });
            let view = sim
                .snapshot()
                .aircraft
                .into_iter()
                .find(|a| a.id == aircraft)
                .expect("aircraft exists");
            if view.status == "inFlight" {
                assert_eq!(view.leg_origin.as_deref(), Some("EDDF"));
                assert_eq!(view.leg_destination.as_deref(), Some("EDDH"));
                assert!(
                    (0.0..=1.0).contains(&view.leg_progress),
                    "progress {} outside 0..1",
                    view.leg_progress
                );
                progress.push(view.leg_progress);
            }
        }

        assert!(
            progress.len() > 10,
            "expected a flight, saw {} minutes airborne",
            progress.len()
        );
        assert!(
            progress.windows(2).all(|w| w[1] >= w[0]),
            "progress went backwards"
        );
        assert!(
            *progress.first().unwrap() < 0.2,
            "should start near the origin"
        );
        assert!(
            *progress.last().unwrap() > 0.8,
            "should end near the destination"
        );
    }

    #[test]
    fn a_grounded_aircraft_has_no_leg() {
        let sim = campaign();
        for view in sim.snapshot().aircraft {
            assert_eq!(view.status, "idle");
            assert!(view.leg_origin.is_none());
            assert!(view.leg_destination.is_none());
            assert_eq!(view.leg_progress, 0.0);
        }
    }

    #[test]
    fn passengers_never_exceed_the_seats_offered() {
        let mut sim = campaign();
        sim.apply(Command::OpenRoute {
            origin: "EDDF".into(),
            destination: "EGLL".into(),
            price: 40.0, // absurdly cheap: maximum demand pressure
            daily_frequency: 6,
        });
        let (aircraft, route) = ids(&sim);
        sim.apply(Command::AssignAircraft {
            aircraft_id: aircraft,
            route_id: route,
        });
        for _ in 0..5 {
            sim.apply(Command::SkipDay);
        }
        for day in &sim.world().history {
            assert!(
                day.passengers <= day.seats_offered,
                "{} passengers in {} seats",
                day.passengers,
                day.seats_offered
            );
        }
    }
}
