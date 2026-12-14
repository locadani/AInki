//! When a study day begins. A day starts at the user's chosen hour in their
//! time zone, not at midnight: at 03:59 it is still yesterday's.

use chrono::{DateTime, NaiveDate, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Debug, Clone, Copy)]
pub struct DayClock {
    pub zone: Tz,
    /// 0 to 23.
    pub start_hour: u32,
}

impl DayClock {
    /// The study day `now` belongs to.
    pub fn day_of(&self, now: DateTime<Utc>) -> NaiveDate {
        let date = now.with_timezone(&self.zone).date_naive();
        // Asking `start_of` keeps the two agreeing when the clocks change.
        if now < self.start_of(date) {
            date.pred_opt().expect("a day before every time we store")
        } else {
            date
        }
    }

    /// The moment the study day begins. A start hour that the clocks skip that
    /// day begins when they jump; one they repeat, the first time.
    pub fn start_of(&self, day: NaiveDate) -> DateTime<Utc> {
        let wanted = day
            .and_hms_opt(self.start_hour, 0, 0)
            .expect("a start hour from 0 to 23");
        // Clocks jump by whole quarters of an hour.
        (0..)
            .map(|quarters| wanted + TimeDelta::minutes(15 * quarters))
            .find_map(|local| self.zone.from_local_datetime(&local).earliest())
            .expect("the clocks go on after a jump")
            .with_timezone(&Utc)
    }
}

#[cfg(test)]
mod tests {
    use chrono_tz::Europe::Rome;

    use super::*;

    fn clock(start_hour: u32) -> DayClock {
        DayClock {
            zone: Rome,
            start_hour,
        }
    }

    fn utc(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    fn date(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn a_day_begins_at_its_start_hour() {
        // Rome is an hour ahead of UTC in December.
        let before = utc("2026-12-14T02:59:00Z");
        let at = utc("2026-12-14T03:00:00Z");
        assert_eq!(clock(4).day_of(before), date("2026-12-13"));
        assert_eq!(clock(4).day_of(at), date("2026-12-14"));
        assert_eq!(clock(4).start_of(date("2026-12-14")), at);
    }

    #[test]
    fn a_start_hour_the_spring_skips_is_when_the_clocks_jump() {
        let day = date("2027-03-28");
        let jump = utc("2027-03-28T01:00:00Z");
        assert_eq!(clock(2).start_of(day), jump);
        assert_eq!(clock(2).day_of(jump), day);
        assert_eq!(
            clock(2).day_of(utc("2027-03-28T00:59:59Z")),
            date("2027-03-27")
        );
    }

    #[test]
    fn a_start_hour_the_autumn_repeats_is_the_first_one() {
        let day = date("2027-10-31");
        // 02:00 by summer time; an hour later the clocks show 02:00 again.
        let first = utc("2027-10-31T00:00:00Z");
        assert_eq!(clock(2).start_of(day), first);
        assert_eq!(clock(2).day_of(first), day);
        assert_eq!(clock(2).day_of(utc("2027-10-31T01:00:00Z")), day);
        assert_eq!(
            clock(2).day_of(utc("2027-10-30T23:59:59Z")),
            date("2027-10-30")
        );
    }
}
