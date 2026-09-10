//! Entity keys. Every mutable game entity lives in a `SlotMap` arena keyed by
//! one of these; ids are stable across a save/load roundtrip and cheap to copy.

use slotmap::new_key_type;

new_key_type! {
    pub struct AircraftId;
    pub struct RouteId;
    pub struct CharterId;
}

/// Airports come from immutable content, not from an arena, so they are keyed
/// by their ICAO-style code instead of a generational index.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct AirportId(pub [u8; 4]);

impl AirportId {
    pub fn new(code: &str) -> Self {
        let mut raw = [b' '; 4];
        for (slot, byte) in raw.iter_mut().zip(code.bytes()) {
            *slot = byte.to_ascii_uppercase();
        }
        Self(raw)
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.0).unwrap_or("????").trim_end()
    }
}

impl core::fmt::Display for AirportId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}
