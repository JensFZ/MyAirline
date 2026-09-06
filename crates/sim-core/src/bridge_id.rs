//! Entity ids cross the language boundary as strings.
//!
//! A `SlotMap` key is 64 bits (index + generation), which does not survive a
//! trip through JSON in JavaScript — anything above 2^53 loses precision
//! silently. Encoding as a string keeps the round trip exact and makes bad ids
//! a parse error instead of a wrong-entity bug.

use slotmap::{Key, KeyData};

pub fn encode<K: Key>(key: K) -> String {
    key.data().as_ffi().to_string()
}

pub fn decode<K: Key>(raw: &str) -> Option<K> {
    let bits: u64 = raw.parse().ok()?;
    let key = KeyData::from_ffi(bits).into();
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::AircraftId;
    use slotmap::SlotMap;

    #[test]
    fn keys_survive_the_round_trip() {
        let mut map: SlotMap<AircraftId, u32> = SlotMap::with_key();
        let key = map.insert(1);
        let decoded: AircraftId = decode(&encode(key)).expect("decodes");
        assert_eq!(decoded, key);
    }

    #[test]
    fn garbage_does_not_panic() {
        assert!(decode::<AircraftId>("not-a-key").is_none());
    }
}
