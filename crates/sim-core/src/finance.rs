//! The finance report.
//!
//! Deliberately a separate query rather than part of the snapshot: the
//! snapshot crosses the bridge several times a second while the clock runs,
//! and two years of daily ledgers would ride along every time for a screen
//! nobody is looking at. The finance screen asks for this when it opens.

use crate::money::Money;
use crate::world::{DayLedger, World};
use serde::{Deserialize, Serialize};

/// How many days of detail the report carries. Two years is what the world
/// keeps, and what every chart on the screen can draw.
const MAX_DAYS: usize = 730;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct FinanceReport {
    /// Closed days, oldest first. The current day is in the snapshot instead,
    /// because it is still moving.
    pub days: Vec<DayFinanceView>,
    /// Rolling windows over the closed days: 7, 30, 90 and 365 days.
    pub week: PeriodView,
    pub month: PeriodView,
    pub quarter: PeriodView,
    pub year: PeriodView,
    /// Everything since the campaign started.
    pub lifetime: PeriodView,
    pub cash: f64,
    pub debt: DebtView,
}

/// What the airline owes and what it could still borrow.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DebtView {
    pub outstanding: f64,
    /// Every loan's daily annuity added up.
    pub daily_payment: f64,
    pub loans: u32,
    /// What the fleet is worth as security.
    pub collateral: f64,
    /// What could still be drawn against it.
    pub headroom: f64,
    /// Weighted average annual rate across the loans, 0 when debt-free.
    pub average_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DayFinanceView {
    /// Day index since the campaign started.
    pub day: u32,
    pub revenue: f64,
    pub expenses: f64,
    pub profit: f64,
    pub passengers: u32,
    pub load_factor: f32,
    pub flights: u32,
}

/// A rolling window, with the cost breakdown the screen shows as a bar.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PeriodView {
    /// Days actually covered; shorter than the window early in a campaign.
    pub days: u32,
    pub revenue: f64,
    pub fuel: f64,
    pub crew: f64,
    pub fees: f64,
    pub maintenance: f64,
    /// Salaries, plus what recruitment and severance cost over the window.
    /// The one operating line that is owed on a day nothing flies.
    pub staff: f64,
    /// Gate leases and what taking them on cost.
    pub gates: f64,
    /// Hangar bays: upkeep, plus what building them cost over the window.
    pub hangars: f64,
    /// Advertising.
    pub marketing: f64,
    /// Penalties for charter work accepted and not delivered.
    pub charter_penalty: f64,
    /// How much of `revenue` came off the charter board rather than the
    /// schedule. A memo, already inside `revenue` - never add it again.
    pub charter_revenue: f64,
    pub expenses: f64,
    pub profit: f64,
    /// Net fleet investment. Not part of `profit`; shown on its own line.
    pub capex: f64,
    /// Interest paid over the window. A financing cost, so it sits below the
    /// operating result rather than inside it.
    pub interest: f64,
    pub passengers: u32,
    pub seats: u32,
    pub flights: u32,
    pub load_factor: f32,
    /// Revenue per passenger — the number that tells you whether the fares are
    /// working, independent of how much you flew.
    pub yield_per_passenger: f64,
    /// Operating cost per flight.
    pub cost_per_flight: f64,
}

impl PeriodView {
    fn of(days: &[DayLedger]) -> Self {
        let mut view = PeriodView {
            days: days.len() as u32,
            revenue: 0.0,
            fuel: 0.0,
            crew: 0.0,
            fees: 0.0,
            maintenance: 0.0,
            staff: 0.0,
            gates: 0.0,
            hangars: 0.0,
            marketing: 0.0,
            charter_penalty: 0.0,
            charter_revenue: 0.0,
            expenses: 0.0,
            profit: 0.0,
            capex: 0.0,
            interest: 0.0,
            passengers: 0,
            seats: 0,
            flights: 0,
            load_factor: 0.0,
            yield_per_passenger: 0.0,
            cost_per_flight: 0.0,
        };

        let mut revenue = Money::ZERO;
        let mut fuel = Money::ZERO;
        let mut crew = Money::ZERO;
        let mut fees = Money::ZERO;
        let mut maintenance = Money::ZERO;
        let mut staff = Money::ZERO;
        let mut gates = Money::ZERO;
        let mut hangars = Money::ZERO;
        let mut marketing = Money::ZERO;
        let mut charter_penalty = Money::ZERO;
        let mut charter_revenue = Money::ZERO;
        let mut capex = Money::ZERO;
        let mut interest = Money::ZERO;

        for day in days {
            revenue += day.revenue;
            fuel += day.fuel_cost;
            crew += day.crew_cost;
            fees += day.airport_fees;
            maintenance += day.maintenance_cost;
            staff += day.staff_cost;
            gates += day.gate_cost;
            hangars += day.hangar_cost;
            marketing += day.marketing_cost;
            charter_penalty += day.charter_penalty;
            charter_revenue += day.charter_revenue;
            capex += day.capex();
            interest += day.interest_paid;
            view.passengers += day.passengers;
            view.seats += day.seats_offered;
            view.flights += day.flights_completed;
        }

        let expenses = fuel
            + crew
            + fees
            + maintenance
            + staff
            + gates
            + hangars
            + marketing
            + charter_penalty;
        view.revenue = revenue.units();
        view.fuel = fuel.units();
        view.crew = crew.units();
        view.fees = fees.units();
        view.maintenance = maintenance.units();
        view.staff = staff.units();
        view.gates = gates.units();
        view.hangars = hangars.units();
        view.marketing = marketing.units();
        view.charter_penalty = charter_penalty.units();
        view.charter_revenue = charter_revenue.units();
        view.expenses = expenses.units();
        view.profit = (revenue - expenses).units();
        view.capex = capex.units();
        view.interest = interest.units();
        view.load_factor = if view.seats == 0 {
            0.0
        } else {
            view.passengers as f32 / view.seats as f32
        };
        view.yield_per_passenger = if view.passengers == 0 {
            0.0
        } else {
            view.revenue / view.passengers as f64
        };
        view.cost_per_flight = if view.flights == 0 {
            0.0
        } else {
            view.expenses / view.flights as f64
        };
        view
    }
}

impl FinanceReport {
    pub fn of(world: &World, content: &sim_content::Content) -> Self {
        let history = &world.history;
        // The current (open) day is not in history yet, so the last closed day
        // is `time.day() - history.len()`-ish; index from the end instead.
        let first_day = world.time.day() as usize - history.len().min(world.time.day() as usize);

        let tail = |count: usize| -> &[DayLedger] {
            let start = history.len().saturating_sub(count);
            &history[start..]
        };

        Self {
            days: history
                .iter()
                .rev()
                .take(MAX_DAYS)
                .rev()
                .enumerate()
                .map(|(index, ledger)| DayFinanceView {
                    day: (first_day + index) as u32,
                    revenue: ledger.revenue.units(),
                    expenses: ledger.expenses().units(),
                    profit: ledger.profit().units(),
                    passengers: ledger.passengers,
                    load_factor: ledger.load_factor(),
                    flights: ledger.flights_completed,
                })
                .collect(),
            week: PeriodView::of(tail(7)),
            month: PeriodView::of(tail(30)),
            quarter: PeriodView::of(tail(90)),
            year: PeriodView::of(tail(365)),
            lifetime: PeriodView::of(history),
            cash: world.airline.cash.units(),
            debt: {
                let outstanding = world.airline.debt();
                let collateral = crate::credit::player_collateral(world, content);
                let weighted: f64 = world
                    .airline
                    .loans
                    .iter()
                    .map(|loan| loan.outstanding.units() * loan.annual_rate)
                    .sum();
                DebtView {
                    outstanding: outstanding.units(),
                    daily_payment: world
                        .airline
                        .loans
                        .iter()
                        .fold(Money::ZERO, |sum, loan| sum + loan.daily_payment)
                        .units(),
                    loans: world.airline.loans.len() as u32,
                    collateral: collateral.units(),
                    headroom: crate::credit::headroom(collateral, outstanding, content).units(),
                    average_rate: if outstanding <= Money::ZERO {
                        0.0
                    } else {
                        weighted / outstanding.units()
                    },
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::new_campaign;
    use crate::time::Date;
    use sim_content::Content;

    fn flown_campaign(days: u32) -> crate::sim::Sim {
        let mut sim = new_campaign(
            "Finance Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            5,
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
        for _ in 0..days {
            sim.apply(Command::SkipDay);
        }
        sim
    }

    #[test]
    fn windows_never_exceed_the_days_available() {
        let sim = flown_campaign(3);
        let report = FinanceReport::of(sim.world(), sim.content());
        assert_eq!(report.days.len(), 3);
        assert_eq!(report.week.days, 3);
        assert_eq!(report.year.days, 3);
        assert_eq!(report.lifetime.days, 3);
    }

    #[test]
    fn windows_are_nested() {
        let sim = flown_campaign(40);
        let report = FinanceReport::of(sim.world(), sim.content());
        assert_eq!(report.week.days, 7);
        assert_eq!(report.month.days, 30);
        assert_eq!(report.lifetime.days, 40);
        // A longer window covers at least as much traffic as a shorter one.
        assert!(report.month.passengers >= report.week.passengers);
        assert!(report.lifetime.passengers >= report.month.passengers);
    }

    #[test]
    fn the_cost_breakdown_adds_up() {
        let sim = flown_campaign(20);
        let report = FinanceReport::of(sim.world(), sim.content());
        let parts = report.month.fuel
            + report.month.crew
            + report.month.fees
            + report.month.maintenance
            + report.month.staff
            + report.month.gates
            + report.month.hangars;
        assert!(
            (parts - report.month.expenses).abs() < 0.01,
            "breakdown {parts} does not match total {}",
            report.month.expenses
        );
        assert!(
            (report.month.revenue - report.month.expenses - report.month.profit).abs() < 0.01,
            "revenue minus expenses does not equal profit"
        );
    }

    /// The identity the screen puts in front of the player: starting cash plus
    /// every day's result minus every day's investment is the cash on hand.
    #[test]
    fn cash_reconciles_with_the_ledger() {
        let mut sim = flown_campaign(10);
        sim.apply(Command::BuyAircraft {
            type_id: "rj-70".into(),
        });
        sim.apply(Command::SkipDay);

        let report = FinanceReport::of(sim.world(), sim.content());
        let starting_cash = 60_000_000.0;
        let expected = starting_cash + report.lifetime.profit - report.lifetime.capex;
        // To the cent: the ledger either explains the cash or it does not.
        assert!(
            (expected - report.cash).abs() < 0.01,
            "expected {expected}, cash is {}",
            report.cash
        );
    }

    /// The identity has to survive borrowing: cash is still explained by what
    /// was earned, invested, borrowed and repaid, with nothing unaccounted for.
    #[test]
    fn cash_reconciles_once_the_airline_carries_debt() {
        let mut sim = flown_campaign(5);
        let report = FinanceReport::of(sim.world(), sim.content());
        let before = report.cash;

        let borrowed = 10_000_000.0;
        let events = sim.apply(Command::TakeLoan { amount: borrowed });
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, crate::Event::CommandRejected { .. })),
            "the starter fleet should support this loan: {events:?}"
        );
        // To the cent, not to the bit: both sides are fixed-point money read
        // out as f64, and `before + borrowed` rounds differently from the sum
        // the ledger arrived at. Exact equality passed only for as long as the
        // numbers happened to be small enough.
        assert!(
            (FinanceReport::of(sim.world(), sim.content()).cash - (before + borrowed)).abs() < 0.01,
            "borrowing puts the cash on the balance immediately"
        );

        for _ in 0..30 {
            sim.apply(Command::SkipDay);
        }

        let after = FinanceReport::of(sim.world(), sim.content());
        let window = &after.lifetime;
        let expected = 60_000_000.0 + borrowed + window.profit
            - window.capex
            - window.interest
            - repaid_principal(sim.world());
        assert!(
            (expected - after.cash).abs() < 0.01,
            "expected {expected}, cash is {}",
            after.cash
        );
        assert!(after.debt.outstanding > 0.0 && after.debt.outstanding < borrowed);
        assert!(
            window.interest > 0.0,
            "servicing the loan should cost interest"
        );
    }

    fn repaid_principal(world: &crate::world::World) -> f64 {
        world
            .history
            .iter()
            .fold(Money::ZERO, |sum, day| sum + day.principal_repaid)
            .units()
    }

    #[test]
    fn borrowing_more_than_the_fleet_supports_is_refused() {
        let mut sim = flown_campaign(1);
        let events = sim.apply(Command::TakeLoan {
            amount: 500_000_000.0,
        });
        assert!(events.iter().any(|e| matches!(
            e,
            crate::Event::CommandRejected {
                reason: crate::Rejection::CreditLimitExceeded { .. }
            }
        )));
    }

    #[test]
    fn repaying_early_clears_the_debt_and_the_daily_payment() {
        let mut sim = flown_campaign(1);
        sim.apply(Command::TakeLoan {
            amount: 10_000_000.0,
        });
        sim.apply(Command::SkipDay);
        let owed = FinanceReport::of(sim.world(), sim.content())
            .debt
            .outstanding;
        assert!(owed > 0.0);

        sim.apply(Command::RepayLoan { amount: owed });
        let after = FinanceReport::of(sim.world(), sim.content());
        assert_eq!(after.debt.outstanding, 0.0);
        assert_eq!(after.debt.loans, 0);
        assert_eq!(after.debt.daily_payment, 0.0);
    }

    #[test]
    fn day_indices_are_contiguous_and_end_at_yesterday() {
        let sim = flown_campaign(6);
        let report = FinanceReport::of(sim.world(), sim.content());
        let days: Vec<u32> = report.days.iter().map(|d| d.day).collect();
        assert_eq!(days, vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(sim.snapshot().day, 6);
    }
}
