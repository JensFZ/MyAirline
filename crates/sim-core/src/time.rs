//! Simulation time.
//!
//! The core has no notion of wall-clock time. It only ever advances by an
//! explicit number of simulated minutes, which is what makes pause, time
//! acceleration and "skip the day" pure presentation concerns and keeps
//! replays byte-identical.

use serde::{Deserialize, Serialize};

pub const MINUTES_PER_DAY: u32 = 1440;

/// Minutes elapsed since the start of the campaign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct SimTime(pub u64);

impl SimTime {
    pub fn day(self) -> u32 {
        (self.0 / MINUTES_PER_DAY as u64) as u32
    }

    pub fn minute_of_day(self) -> u32 {
        (self.0 % MINUTES_PER_DAY as u64) as u32
    }

    pub fn advanced_by(self, minutes: u32) -> Self {
        Self(self.0 + minutes as u64)
    }

    /// Minutes left until midnight; 0 only when exactly at midnight.
    pub fn minutes_until_next_day(self) -> u32 {
        MINUTES_PER_DAY - self.minute_of_day()
    }
}

/// A civil date, derived from `SimTime` plus the campaign's start date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Date {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl Date {
    /// Days since 1970-01-01. Howard Hinnant's civil calendar algorithm.
    pub fn to_days(self) -> i64 {
        let y = if self.month <= 2 {
            self.year - 1
        } else {
            self.year
        } as i64;
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let m = self.month as i64;
        let d = self.day as i64;
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    pub fn from_days(days: i64) -> Self {
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        Self {
            year: (if m <= 2 { y + 1 } else { y }) as i32,
            month: m as u32,
            day: d as u32,
        }
    }

    pub fn plus_days(self, days: u32) -> Self {
        Self::from_days(self.to_days() + days as i64)
    }

    /// 0 = Monday .. 6 = Sunday. Demand profiles vary by weekday, so the sim
    /// needs this and not just the date.
    pub fn weekday(self) -> u32 {
        (self.to_days().rem_euclid(7) as u32 + 3) % 7
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_date_roundtrips() {
        for days in [-20_000i64, 0, 1, 12_345, 19_000, 100_000] {
            assert_eq!(Date::from_days(days).to_days(), days);
        }
    }

    #[test]
    fn known_weekdays() {
        // 1970-01-01 was a Thursday.
        assert_eq!(
            Date {
                year: 1970,
                month: 1,
                day: 1
            }
            .weekday(),
            3
        );
        // 2026-09-06 is a Sunday.
        assert_eq!(
            Date {
                year: 2026,
                month: 9,
                day: 6
            }
            .weekday(),
            6
        );
    }

    #[test]
    fn sim_time_splits_into_day_and_minute() {
        let t = SimTime(MINUTES_PER_DAY as u64 * 3 + 615);
        assert_eq!(t.day(), 3);
        assert_eq!(t.minute_of_day(), 615);
        assert_eq!(t.minutes_until_next_day(), MINUTES_PER_DAY - 615);
    }
}
