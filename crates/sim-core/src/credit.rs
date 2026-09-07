//! Borrowing, for the player and for the rivals.
//!
//! One set of rules for everybody. An airline pledges its fleet, a lender
//! advances a share of what that fleet is worth, and the rate rises with how
//! much of it is already mortgaged. Every day each loan takes a fixed payment:
//! part interest, part principal.
//!
//! This exists because without it an airline that has turned its cash into
//! aircraft can never buy another, however good the next route looks — which is
//! exactly the state the rivals nearest the player were ending up in.

use crate::money::Money;
use crate::world::{Competitor, Loan, World};
use sim_content::Content;
use sim_econ::credit;

/// What one day of servicing every loan costs, split into the part that is an
/// expense and the part that just moves debt to equity.
pub struct Servicing {
    pub interest: Money,
    pub principal: Money,
}

/// Takes one day's payment from every loan and drops the settled ones.
pub fn service(loans: &mut Vec<Loan>) -> Servicing {
    let mut interest = Money::ZERO;
    let mut principal = Money::ZERO;

    for loan in loans.iter_mut() {
        let (day_interest, day_principal) = credit::split_payment(
            loan.outstanding.units(),
            loan.annual_rate,
            loan.daily_payment.units(),
        );
        let day_interest = Money::from_f64(day_interest);
        let day_principal = Money::from_f64(day_principal);
        loan.outstanding -= day_principal;
        interest += day_interest;
        principal += day_principal;
    }

    loans.retain(|loan| !loan.is_settled());
    Servicing {
        interest,
        principal,
    }
}

/// What the player's fleet is worth as collateral.
///
/// Depreciated by condition, because a worn aircraft is worth less, and by a
/// used-market haircut, because that is what a lender could actually recover.
pub fn player_collateral(world: &World, content: &Content) -> Money {
    const USED_HAIRCUT: f64 = 0.75;
    world
        .aircraft
        .iter()
        .filter_map(|(_, aircraft)| {
            content
                .aircraft_type(&aircraft.type_id)
                .map(|t| t.price * (aircraft.condition as f64 / 100.0) * USED_HAIRCUT)
        })
        .fold(Money::ZERO, |sum, value| sum + Money::from_f64(value))
}

/// What a rival's fleet is worth as collateral. Rivals have no condition to
/// track, so the haircut alone stands in for wear.
pub fn competitor_collateral(airline: &Competitor, content: &Content) -> Money {
    const USED_HAIRCUT: f64 = 0.7;
    airline
        .routes
        .iter()
        .filter_map(|route| {
            content
                .aircraft_type(&route.type_id)
                .map(|t| t.price * USED_HAIRCUT)
        })
        .fold(Money::ZERO, |sum, value| sum + Money::from_f64(value))
}

/// How much more this airline could borrow right now.
pub fn headroom(collateral: Money, debt: Money, content: &Content) -> Money {
    Money::from_f64(credit::credit_limit(
        collateral.units(),
        debt.units(),
        &content.economy,
    ))
}

/// Headroom for buying an aircraft, where the aircraft itself is security.
///
/// Uses the cheapest type in the catalogue as the stand-in asset, so the number
/// a rival is given when it decides matches what it can actually arrange when
/// it buys.
pub fn purchase_headroom(collateral: Money, debt: Money, content: &Content) -> Money {
    let cheapest = content
        .aircraft_types()
        .map(|t| t.price)
        .fold(f64::INFINITY, f64::min);
    let asset = if cheapest.is_finite() {
        Money::from_f64(cheapest)
    } else {
        Money::ZERO
    };
    headroom(collateral + asset, debt, content)
}

/// Signs a loan for `amount` against a fleet that already includes whatever the
/// money is being spent on.
///
/// An aircraft is collateral for its own financing - that is the entire basis
/// of asset finance. Leaving it out means an airline can only borrow against
/// what it already owns, so a small one can never buy its second aircraft: it
/// needs half the price in cash before a lender will look at it. That trap is
/// what kept the rivals nearest the player frozen at two routes.
pub fn arrange_for_purchase(
    amount: Money,
    existing_collateral: Money,
    asset_value: Money,
    debt: Money,
    day: u32,
    content: &Content,
) -> Option<Loan> {
    arrange(
        amount,
        existing_collateral + asset_value,
        debt,
        day,
        content,
    )
}

/// Signs a loan for `amount`, at the rate the airline's current leverage earns
/// it. Returns `None` if the airline cannot borrow that much.
pub fn arrange(
    amount: Money,
    collateral: Money,
    debt: Money,
    day: u32,
    content: &Content,
) -> Option<Loan> {
    if amount <= Money::ZERO || amount > headroom(collateral, debt, content) {
        return None;
    }
    // The rate is set by the leverage after this loan, so borrowing the last
    // available euro is priced like the risk it is.
    let leverage = if collateral <= Money::ZERO {
        1.0
    } else {
        ((debt + amount).units() / collateral.units()).clamp(0.0, 1.0)
    };
    let rate = credit::offered_rate(leverage, &content.economy);
    let term = content.economy.loan_term_days;
    Some(Loan {
        principal: amount,
        outstanding: amount,
        annual_rate: rate,
        term_days: term,
        taken_on_day: day,
        daily_payment: Money::from_f64(credit::daily_payment(amount.units(), rate, term)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::Command;
    use crate::sim::new_campaign;
    use crate::time::Date;

    fn content() -> Content {
        Content::embedded().unwrap()
    }

    #[test]
    fn a_starter_fleet_can_borrow_against_itself() {
        let sim = new_campaign(
            "Credit Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            3,
            content(),
        )
        .unwrap();
        let collateral = player_collateral(sim.world(), sim.content());
        assert!(collateral > Money::ZERO, "two aircraft are worth something");
        let room = headroom(collateral, Money::ZERO, sim.content());
        assert!(
            room > Money::ZERO && room < collateral,
            "the advance is a share of the fleet"
        );
    }

    #[test]
    fn an_airline_with_no_fleet_can_borrow_nothing() {
        let mut sim = new_campaign(
            "Credit Air",
            "EDDF",
            Date {
                year: 2000,
                month: 1,
                day: 1,
            },
            3,
            content(),
        )
        .unwrap();
        for aircraft in sim.snapshot().aircraft {
            sim.apply(Command::SellAircraft {
                aircraft_id: aircraft.id,
            });
        }
        let collateral = player_collateral(sim.world(), sim.content());
        assert_eq!(collateral, Money::ZERO);
        assert_eq!(
            headroom(collateral, Money::ZERO, sim.content()),
            Money::ZERO
        );
    }

    #[test]
    fn borrowing_beyond_the_limit_is_refused() {
        let content = content();
        let collateral = Money::from_units(100_000_000);
        let room = headroom(collateral, Money::ZERO, &content);
        assert!(arrange(room, collateral, Money::ZERO, 0, &content).is_some());
        assert!(arrange(
            room + Money::from_units(1),
            collateral,
            Money::ZERO,
            0,
            &content
        )
        .is_none());
        assert!(arrange(Money::ZERO, collateral, Money::ZERO, 0, &content).is_none());
    }

    #[test]
    fn a_more_leveraged_airline_pays_more() {
        let content = content();
        let collateral = Money::from_units(100_000_000);
        let small = arrange(
            Money::from_units(5_000_000),
            collateral,
            Money::ZERO,
            0,
            &content,
        )
        .unwrap();
        let large = arrange(
            headroom(collateral, Money::ZERO, &content),
            collateral,
            Money::ZERO,
            0,
            &content,
        )
        .unwrap();
        assert!(large.annual_rate > small.annual_rate);
    }

    #[test]
    fn servicing_retires_the_debt_and_drops_the_loan() {
        let content = content();
        let collateral = Money::from_units(100_000_000);
        let loan = arrange(
            Money::from_units(10_000_000),
            collateral,
            Money::ZERO,
            0,
            &content,
        )
        .unwrap();
        let mut loans = vec![loan];

        let first = service(&mut loans);
        assert!(first.interest > Money::ZERO);
        assert!(first.principal > Money::ZERO);
        assert_eq!(loans.len(), 1);
        assert!(loans[0].outstanding < loans[0].principal);

        for _ in 0..content.economy.loan_term_days + 5 {
            if loans.is_empty() {
                break;
            }
            service(&mut loans);
        }
        assert!(
            loans.is_empty(),
            "the loan should be paid off within its term"
        );
    }

    /// The bootstrap case: an airline with one aircraft buying its second.
    #[test]
    fn the_aircraft_being_bought_secures_its_own_loan() {
        let content = content();
        let owned = Money::from_units(36_000_000); // one aircraft, depreciated
        let price = Money::from_units(52_000_000);
        let shortfall = Money::from_units(44_000_000);

        assert!(
            arrange(shortfall, owned, Money::ZERO, 0, &content).is_none(),
            "against the existing fleet alone this is out of reach"
        );
        assert!(
            arrange_for_purchase(shortfall, owned, price, Money::ZERO, 0, &content).is_some(),
            "counting the new aircraft, the lender can advance it"
        );
    }

    #[test]
    fn servicing_nothing_costs_nothing() {
        let mut loans = Vec::new();
        let servicing = service(&mut loans);
        assert_eq!(servicing.interest, Money::ZERO);
        assert_eq!(servicing.principal, Money::ZERO);
    }
}
