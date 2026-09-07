//! Save slot identity and metadata.
//!
//! The core does no I/O, so it does not know where a save lives — but it does
//! own two things the storage layers must not each invent for themselves: what
//! a legal slot name is, and what a save says about itself.

use crate::world::World;
use serde::{Deserialize, Serialize};

/// What a save is worth showing in a list, without loading the campaign.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SaveSlotView {
    pub slot: String,
    pub airline: String,
    /// In-game date, ISO.
    pub date: String,
    pub day: u32,
    pub cash: f64,
    pub aircraft: u32,
    pub routes: u32,
    /// When it was written, in milliseconds since the Unix epoch. The UI
    /// formats it; the storage layer supplies it, because only it knows.
    pub saved_at: f64,
    /// True for slots the game wrote by itself.
    pub autosave: bool,
}

impl SaveSlotView {
    pub fn describe(slot: &str, world: &World, saved_at: f64) -> Self {
        let date = world.date();
        Self {
            slot: slot.to_string(),
            airline: world.airline.name.clone(),
            date: format!("{:04}-{:02}-{:02}", date.year, date.month, date.day),
            day: world.time.day(),
            cash: world.airline.cash.units(),
            aircraft: world.aircraft.len() as u32,
            routes: world.routes.len() as u32,
            saved_at,
            autosave: is_autosave(slot),
        }
    }
}

/// Slots the game writes on its own, rotating through them so a bad decision
/// is always a few days recoverable.
pub const AUTOSAVE_SLOTS: usize = 5;

pub fn autosave_slot(day: u32) -> String {
    format!("auto-{}", day as usize % AUTOSAVE_SLOTS)
}

pub fn is_autosave(slot: &str) -> bool {
    slot.starts_with("auto-")
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SlotError {
    #[error("slot name must not be empty")]
    Empty,
    #[error("slot name is too long (max {max} characters)")]
    TooLong { max: usize },
    #[error("slot name may only contain letters, digits, '-' and '_'")]
    IllegalCharacters,
}

const MAX_SLOT_LENGTH: usize = 48;

/// Validates a slot name coming from the UI.
///
/// The name becomes a filename on desktop and mobile, so this is the boundary
/// that keeps `../../` and absolute paths out of the save directory. Rejecting
/// rather than sanitising is deliberate: silently renaming someone's save is
/// worse than telling them the name is not allowed.
pub fn validate_slot(name: &str) -> Result<&str, SlotError> {
    if name.is_empty() {
        return Err(SlotError::Empty);
    }
    if name.len() > MAX_SLOT_LENGTH {
        return Err(SlotError::TooLong {
            max: MAX_SLOT_LENGTH,
        });
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(SlotError::IllegalCharacters);
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_names_pass() {
        for name in ["quicksave", "Kampagne_2", "auto-0", "a"] {
            assert!(validate_slot(name).is_ok(), "{name} should be allowed");
        }
    }

    #[test]
    fn path_traversal_is_rejected() {
        for name in [
            "..",
            "../secret",
            "a/b",
            "a\\b",
            "C:",
            "save.txt",
            "with space",
        ] {
            assert_eq!(
                validate_slot(name),
                Err(SlotError::IllegalCharacters),
                "{name} should be rejected"
            );
        }
    }

    #[test]
    fn empty_and_overlong_are_rejected() {
        assert_eq!(validate_slot(""), Err(SlotError::Empty));
        let long = "a".repeat(MAX_SLOT_LENGTH + 1);
        assert_eq!(
            validate_slot(&long),
            Err(SlotError::TooLong {
                max: MAX_SLOT_LENGTH
            })
        );
    }

    #[test]
    fn autosaves_rotate_and_are_recognisable() {
        let slots: Vec<String> = (0..7).map(autosave_slot).collect();
        assert_eq!(slots[0], "auto-0");
        assert_eq!(
            slots[5], "auto-0",
            "should wrap after {AUTOSAVE_SLOTS} days"
        );
        assert!(slots.iter().all(|s| is_autosave(s)));
        assert!(!is_autosave("quicksave"));
        // Every generated name must survive validation, or the game cannot
        // write its own saves.
        assert!(slots.iter().all(|s| validate_slot(s).is_ok()));
    }
}
