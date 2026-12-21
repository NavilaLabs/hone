use std::fmt::{Display, Formatter, Result as Written};
use std::str::FromStr;

use crate::{Id, Malformed};

/// The scope of an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// Accounts, devices, project keys, and the protocol version.
    Tenant,
    /// A layer, a project as a layer, or the personal layer of an account.
    Layer(Id),
    /// A project with the drafts and number records of its objects.
    Project(Id),
    /// An object below a project.
    Part {
        /// The project.
        project: Id,
        /// The object.
        part: Part,
    },
}

/// An object below a project that has a scope of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Part {
    /// A ticket.
    Ticket(Id),
    /// A document.
    Document(Id),
    /// A question.
    Question(Id),
    /// A copy of a web page.
    Page(Id),
    /// A session of work on a ticket.
    Session {
        /// The ticket.
        ticket: Id,
        /// The session.
        session: Id,
    },
    /// A change of a ticket.
    Change {
        /// The ticket.
        ticket: Id,
        /// The change.
        change: Id,
    },
}

impl Scope {
    /// The project the scope is or lies below. A project's layer scope belongs to none.
    #[must_use]
    pub fn project(&self) -> Option<Id> {
        match self {
            Self::Tenant | Self::Layer(_) => None,
            Self::Project(project) | Self::Part { project, .. } => Some(*project),
        }
    }

    /// Whether `other` is this scope or lies below it.
    #[must_use]
    pub fn contains(&self, other: &Self) -> bool {
        if self == other {
            return true;
        }
        match (self, other) {
            (Self::Project(project), Self::Part { project: of, .. }) => project == of,
            (
                Self::Part {
                    project,
                    part: Part::Ticket(ticket),
                },
                Self::Part {
                    project: of,
                    part: Part::Session { ticket: on, .. } | Part::Change { ticket: on, .. },
                },
            ) => project == of && ticket == on,
            _ => false,
        }
    }
}

impl Display for Scope {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Written {
        match self {
            Self::Tenant => formatter.write_str("tenant"),
            Self::Layer(layer) => write!(formatter, "layer/{layer}"),
            Self::Project(project) => write!(formatter, "project/{project}"),
            Self::Part { project, part } => {
                write!(formatter, "project/{project}/")?;
                match part {
                    Part::Ticket(ticket) => write!(formatter, "ticket/{ticket}"),
                    Part::Document(document) => write!(formatter, "document/{document}"),
                    Part::Question(question) => write!(formatter, "question/{question}"),
                    Part::Page(page) => write!(formatter, "page/{page}"),
                    Part::Session { ticket, session } => {
                        write!(formatter, "ticket/{ticket}/session/{session}")
                    }
                    Part::Change { ticket, change } => {
                        write!(formatter, "ticket/{ticket}/change/{change}")
                    }
                }
            }
        }
    }
}

impl FromStr for Scope {
    type Err = Malformed;

    fn from_str(text: &str) -> Result<Self, Malformed> {
        let malformed = || Malformed {
            expected: "scope",
            found: text.to_owned(),
        };
        let id = |text: &str| text.parse::<Id>().map_err(|_| malformed());
        let segments: Vec<&str> = text.split('/').collect();
        let (project, part) = match segments[..] {
            ["tenant"] => return Ok(Self::Tenant),
            ["layer", layer] => return Ok(Self::Layer(id(layer)?)),
            ["project", project] => return Ok(Self::Project(id(project)?)),
            ["project", project, "ticket", ticket] => (project, Part::Ticket(id(ticket)?)),
            ["project", project, "document", document] => (project, Part::Document(id(document)?)),
            ["project", project, "question", question] => (project, Part::Question(id(question)?)),
            ["project", project, "page", page] => (project, Part::Page(id(page)?)),
            ["project", project, "ticket", ticket, "session", session] => (
                project,
                Part::Session {
                    ticket: id(ticket)?,
                    session: id(session)?,
                },
            ),
            ["project", project, "ticket", ticket, "change", change] => (
                project,
                Part::Change {
                    ticket: id(ticket)?,
                    change: id(change)?,
                },
            ),
            _ => return Err(malformed()),
        };
        Ok(Self::Part {
            project: id(project)?,
            part,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Scope;

    const A: &str = "019b2c50-1c22-7e44-a1b2-3c4d5e6f7a01";
    const B: &str = "019b2c50-1c22-7e44-a1b2-3c4d5e6f7a02";

    fn scope(text: &str) -> Scope {
        text.parse().expect(text)
    }

    #[test]
    fn contains_itself_and_what_lies_below() {
        let project = scope(&format!("project/{A}"));
        let ticket = scope(&format!("project/{A}/ticket/{B}"));
        let session = scope(&format!("project/{A}/ticket/{B}/session/{A}"));
        let change = scope(&format!("project/{A}/ticket/{B}/change/{A}"));
        for (above, below) in [
            (&project, &project),
            (&project, &ticket),
            (&project, &session),
            (&ticket, &session),
            (&ticket, &change),
        ] {
            assert!(above.contains(below), "{above} contains {below}");
        }
        for (one, other) in [
            (&ticket, &project),
            (&session, &change),
            (
                &ticket,
                &scope(&format!("project/{A}/ticket/{A}/session/{A}")),
            ),
            (
                &ticket,
                &scope(&format!("project/{B}/ticket/{B}/session/{A}")),
            ),
            (&ticket, &scope(&format!("project/{A}/document/{B}"))),
            (&project, &scope(&format!("project/{B}/ticket/{B}"))),
            (&project, &scope(&format!("layer/{A}"))),
            (&Scope::Tenant, &project),
        ] {
            assert!(!one.contains(other), "{one} does not contain {other}");
        }
    }
}
