use std::fmt::{Display, Formatter, Result as Written};
use std::str::FromStr;

use crate::{Malformed, Time};

/// The ID of an object or an event: a UUIDv7 (RFC 9562), written in lowercase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(u128);

const VERSION: u128 = 0x7 << 76;
const VERSION_MASK: u128 = 0xf << 76;
const VARIANT: u128 = 0b10 << 62;
const VARIANT_MASK: u128 = 0b11 << 62;
const HYPHENS: [usize; 4] = [8, 13, 18, 23];

impl Id {
    /// A new ID with the time of the system clock.
    ///
    /// # Panics
    ///
    /// Panics when the operating system provides no random numbers.
    #[must_use]
    pub fn generate() -> Self {
        let mut random = [0; 16];
        getrandom::fill(&mut random).expect("the operating system provides random numbers");
        let random = u128::from_be_bytes(random) >> 48;
        let time = u128::from(Time::now().milliseconds()) << 80;
        Self((time | random) & !VERSION_MASK & !VARIANT_MASK | VERSION | VARIANT)
    }
}

impl Display for Id {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        let digits = format!("{:032x}", self.0);
        write!(
            formatter,
            "{}-{}-{}-{}-{}",
            &digits[..8],
            &digits[8..12],
            &digits[12..16],
            &digits[16..20],
            &digits[20..]
        )
    }
}

impl FromStr for Id {
    type Err = Malformed;

    fn from_str(text: &str) -> Result<Self, Malformed> {
        let well_formed = text.len() == 36
            && text.bytes().enumerate().all(|(index, byte)| {
                if HYPHENS.contains(&index) {
                    byte == b'-'
                } else {
                    matches!(byte, b'0'..=b'9' | b'a'..=b'f')
                }
            });
        well_formed
            .then(|| u128::from_str_radix(&text.replace('-', ""), 16).ok())
            .flatten()
            .filter(|value| value & VERSION_MASK == VERSION && value & VARIANT_MASK == VARIANT)
            .map(Self)
            .ok_or_else(|| Malformed {
                expected: "ID",
                found: text.to_owned(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::Id;
    use crate::Time;

    #[test]
    fn generated_ids_are_valid_distinct_and_hold_the_time() {
        let before = Time::now().milliseconds();
        let (one, other) = (Id::generate(), Id::generate());
        let after = Time::now().milliseconds();
        assert_ne!(one, other);
        assert_eq!(one.to_string().parse(), Ok(one));
        let hex = one.to_string().replace('-', "");
        let time = u64::from_str_radix(&hex[..12], 16).expect("hexadecimal");
        assert!((before..=after).contains(&time));
    }
}
