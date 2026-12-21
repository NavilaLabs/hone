use std::fmt::{Display, Formatter, Result as Written};
use std::str::FromStr;
use std::time::SystemTime;

use crate::Malformed;

const DAY: u64 = 86_400_000;

/// A point in time in UTC with milliseconds, written `YYYY-MM-DDTHH:MM:SS.sssZ`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Time(u64);

impl Time {
    /// The time of the system clock.
    ///
    /// # Panics
    ///
    /// Panics when the clock stands before 1970.
    #[must_use]
    pub fn now() -> Self {
        let elapsed = SystemTime::UNIX_EPOCH
            .elapsed()
            .expect("the clock stands after 1970");
        Self(u64::try_from(elapsed.as_millis()).expect("the clock stands before the year 9999"))
    }

    /// The milliseconds since 1970-01-01T00:00:00.000Z.
    #[must_use]
    pub fn milliseconds(self) -> u64 {
        self.0
    }
}

impl Display for Time {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        let (year, month, day) = civil_from_days(self.0 / DAY);
        let rest = self.0 % DAY;
        write!(
            formatter,
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
            rest / 3_600_000,
            rest / 60_000 % 60,
            rest / 1000 % 60,
            rest % 1000
        )
    }
}

impl FromStr for Time {
    type Err = Malformed;

    /// Reads a time from 1970 on.
    fn from_str(text: &str) -> Result<Self, Malformed> {
        let number = |from: usize, to: usize| text.get(from..to)?.parse::<u64>().ok();
        let read = || {
            let days = days_from_civil(number(0, 4)?, number(5, 7)?, number(8, 10)?)?;
            let minutes = number(11, 13)? * 60 + number(14, 16)?;
            let seconds = minutes * 60 + number(17, 19)?;
            Some(Self(days * DAY + seconds * 1000 + number(20, 23)?))
        };
        // Only a real calendar day and time in the one notation is written back unchanged.
        read()
            .filter(|time| time.to_string() == text)
            .ok_or_else(|| Malformed {
                expected: "time",
                found: text.to_owned(),
            })
    }
}

// Howard Hinnant's algorithms: https://howardhinnant.github.io/date_algorithms.html
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let shifted = days + 719_468;
    let era = shifted / 146_097;
    let day_of_era = shifted % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    (year_of_era + era * 400 + u64::from(month <= 2), month, day)
}

fn days_from_civil(year: u64, month: u64, day: u64) -> Option<u64> {
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let year = year - u64::from(month <= 2);
    let era = year / 400;
    let year_of_era = year % 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    Some(era * 146_097 + day_of_era - 719_468)
}

#[cfg(test)]
mod tests {
    use super::Time;

    #[test]
    fn reads_and_writes_known_times() {
        // Computed with `date -u -d <time> +%s%3N`.
        for (text, milliseconds) in [
            ("1970-01-01T00:00:00.000Z", 0),
            ("2000-02-29T23:59:59.999Z", 951_868_799_999),
            ("2026-12-21T09:01:02.003Z", 1_797_843_662_003),
            ("2100-03-01T00:00:00.000Z", 4_107_542_400_000),
        ] {
            let time: Time = text.parse().expect(text);
            assert_eq!(time.milliseconds(), milliseconds, "{text}");
            assert_eq!(time.to_string(), text);
        }
    }

    #[test]
    fn rejects_other_notations_and_days_that_do_not_exist() {
        for text in [
            "2026-02-29T00:00:00.000Z",
            "2026-13-01T00:00:00.000Z",
            "2026-12-21T24:00:00.000Z",
            "2026-12-21T09:01:02Z",
            "2026-12-21T09:01:02.003+00:00",
            "2026-12-21 09:01:02.003Z",
            "",
        ] {
            assert!(text.parse::<Time>().is_err(), "{text}");
        }
    }
}
