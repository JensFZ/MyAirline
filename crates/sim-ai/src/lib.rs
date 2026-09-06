//! Competitor airlines.
//!
//! Only the personality model is in place so far; the decision logic lands in
//! M4. The types are defined now because the world state and save format have
//! to carry them from the start — retrofitting competitors into existing saves
//! later is exactly the kind of migration worth avoiding.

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
    /// Multiplier applied to the reference fare when this airline prices a
    /// route.
    pub fn price_bias(self) -> f64 {
        match self {
            Personality::LowCost => 0.74,
            Personality::Premium => 1.28,
            Personality::RegionalIncumbent => 1.05,
            Personality::Expansionist => 0.92,
        }
    }

    /// Willingness to open a route whose modelled profit is still thin.
    pub fn expansion_appetite(self) -> f64 {
        match self {
            Personality::LowCost => 0.6,
            Personality::Premium => 0.35,
            Personality::RegionalIncumbent => 0.2,
            Personality::Expansionist => 0.95,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Competitor {
    pub name: String,
    pub personality: Personality,
    /// Home airport code.
    pub base: String,
    /// 0..=100, moves with punctuality and service spend.
    pub reputation: f32,
    /// Cash in whole currency units. Competitors use a simplified balance
    /// sheet; only the player gets the full ledger.
    pub cash: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_are_distinguishable() {
        assert!(Personality::LowCost.price_bias() < Personality::Premium.price_bias());
        assert!(
            Personality::Expansionist.expansion_appetite()
                > Personality::RegionalIncumbent.expansion_appetite()
        );
    }
}
