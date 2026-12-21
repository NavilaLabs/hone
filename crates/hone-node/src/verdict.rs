use std::fmt::{Display, Formatter, Result as Written};

/// Whether an event counts, decided at its position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The event counts.
    Accepted,
    /// The event stays visible and changes nothing.
    Rejected {
        /// The code of the specification.
        code: String,
        /// The reason in words.
        message: String,
    },
    /// This node cannot tell, because it does not implement the rules, does not read what they
    /// need, or no longer has the event.
    Undecided {
        /// What is missing.
        reason: String,
    },
}

impl Display for Verdict {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        match self {
            Self::Accepted => formatter.write_str("accepted"),
            Self::Rejected { code, message } => write!(formatter, "rejected, {code}: {message}"),
            Self::Undecided { reason } => write!(formatter, "undecided: {reason}"),
        }
    }
}

/// Every way a check ends other than passing.
pub(crate) type Check<T = ()> = Result<T, Verdict>;

pub(crate) fn reject<T>(code: &str, message: impl Into<String>) -> Check<T> {
    Err(Verdict::Rejected {
        code: code.to_owned(),
        message: message.into(),
    })
}

pub(crate) fn undecided<T>(reason: impl Into<String>) -> Check<T> {
    Err(Verdict::Undecided {
        reason: reason.into(),
    })
}

/// Passes where the condition holds.
pub(crate) fn require(condition: bool, code: &str, message: impl Into<String>) -> Check {
    if condition {
        Ok(())
    } else {
        reject(code, message)
    }
}
