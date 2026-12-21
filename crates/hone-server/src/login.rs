use std::collections::{BTreeSet, HashMap};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use hone_protocol::{Hash, Id};

const CHALLENGE_LASTS: Duration = Duration::from_secs(60);
const SESSION_LASTS: Duration = Duration::from_secs(60 * 60);
const SESSIONS_PER_DEVICE: usize = 16;
/// How far requests of one session may overtake each other.
const OVERTAKING: u64 = 1024;

/// Who is logged in. Everything lives in memory only: a restart ends every session.
pub(crate) struct Logins {
    secret: [u8; 32],
    started: Instant,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The challenges that were answered, until they expire.
    answered: HashMap<String, Instant>,
    sessions: HashMap<String, Session>,
}

struct Session {
    tenant: Id,
    device: Id,
    since: Instant,
    highest: u64,
    /// The latest numbers of its requests.
    used: BTreeSet<u64>,
}

impl Logins {
    pub(crate) fn new() -> Self {
        Self {
            secret: random(),
            started: Instant::now(),
            state: Mutex::default(),
        }
    }

    /// A challenge for a tenant. It holds its own proof, so that asking for challenges fills no
    /// memory.
    pub(crate) fn challenge(&self, tenant: Id) -> String {
        let issued = self.started.elapsed().as_millis();
        let body = format!("{issued}.{}", hexadecimal(&random()));
        format!("{body}.{}", self.proof(tenant, &body))
    }

    /// Whether the challenge was issued for the tenant and is not too old.
    pub(crate) fn is_open(&self, tenant: Id, challenge: &str) -> bool {
        let Some((body, proof)) = challenge.rsplit_once('.') else {
            return false;
        };
        // Comparing hashes tells an attacker nothing by the time it takes.
        let genuine = Hash::of(proof.as_bytes()) == Hash::of(self.proof(tenant, body).as_bytes());
        let issued = body.split('.').next().and_then(|text| text.parse().ok());
        genuine
            && issued.is_some_and(|issued| {
                self.started.elapsed() < Duration::from_millis(issued) + CHALLENGE_LASTS
            })
    }

    /// Opens a session for a verified answer and returns its name, or `None` where the challenge
    /// was answered before. The name is no secret: every request is signed.
    pub(crate) fn open(&self, tenant: Id, device: Id, challenge: &str) -> Option<String> {
        let now = Instant::now();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .answered
            .retain(|_, since| now - *since < CHALLENGE_LASTS);
        state
            .sessions
            .retain(|_, session| now - session.since < SESSION_LASTS);
        if state.answered.insert(challenge.to_owned(), now).is_some() {
            return None;
        }
        let mut own: Vec<_> = state
            .sessions
            .iter()
            .filter(|(_, session)| session.tenant == tenant && session.device == device)
            .map(|(name, session)| (session.since, name.clone()))
            .collect();
        if own.len() >= SESSIONS_PER_DEVICE {
            own.sort_by_key(|(since, _)| *since);
            state.sessions.remove(&own[0].1);
        }
        let name = hexadecimal(&random());
        let session = Session {
            tenant,
            device,
            since: now,
            highest: 0,
            used: BTreeSet::new(),
        };
        state.sessions.insert(name.clone(), session);
        Some(name)
    }

    /// The device of a session at a tenant.
    pub(crate) fn device(&self, tenant: Id, name: &str) -> Option<Id> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let session = state.sessions.get(name)?;
        (session.tenant == tenant && session.since.elapsed() < SESSION_LASTS)
            .then_some(session.device)
    }

    /// Uses up the number of a verified request. Returns whether the session had not used it.
    pub(crate) fn count(&self, name: &str, number: u64) -> bool {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(session) = state.sessions.get_mut(name) else {
            return false;
        };
        session.highest = session.highest.max(number);
        let oldest = session.highest.saturating_sub(OVERTAKING);
        session.used = session.used.split_off(&oldest);
        number >= oldest && session.used.insert(number)
    }

    fn proof(&self, tenant: Id, body: &str) -> String {
        let mut bytes = self.secret.to_vec();
        bytes.extend(format!("{tenant}.{body}").into_bytes());
        // Hashed twice, so that nobody can extend the message of a known proof.
        let inner = Hash::of(&bytes).to_string();
        let mut outer = self.secret.to_vec();
        outer.extend(inner.into_bytes());
        Hash::of(&outer).to_string()
    }
}

fn random() -> [u8; 32] {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the operating system provides random numbers");
    bytes
}

fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use hone_protocol::Id;

    use super::{Logins, SESSIONS_PER_DEVICE};

    #[test]
    fn a_challenge_counts_once_for_its_tenant() {
        let logins = Logins::new();
        let (tenant, other, device) = (Id::generate(), Id::generate(), Id::generate());
        let challenge = logins.challenge(tenant);
        assert!(logins.is_open(tenant, &challenge));
        assert!(!logins.is_open(other, &challenge));
        assert!(!logins.is_open(tenant, &format!("9{challenge}")));
        assert!(!Logins::new().is_open(tenant, &challenge));
        let name = logins.open(tenant, device, &challenge).expect("a session");
        assert_eq!(logins.device(tenant, &name), Some(device));
        assert_eq!(logins.device(other, &name), None);
        assert_eq!(logins.open(tenant, device, &challenge), None);
    }

    #[test]
    fn a_number_counts_once_also_out_of_order() {
        let logins = Logins::new();
        let tenant = Id::generate();
        let challenge = logins.challenge(tenant);
        let name = logins
            .open(tenant, Id::generate(), &challenge)
            .expect("a session");
        let counts = [1, 3, 2, 3, 5000, 4999, 1, 4, 4999, 5001].map(|n| logins.count(&name, n));
        let expected = [
            true, true, true, false, true, true, false, false, false, true,
        ];
        assert_eq!(counts, expected);
        assert!(!logins.count("other", 1));
    }

    #[test]
    fn a_new_session_ends_the_oldest_of_too_many() {
        let logins = Logins::new();
        let (tenant, device) = (Id::generate(), Id::generate());
        let names: Vec<String> = (0..=SESSIONS_PER_DEVICE)
            .map(|_| {
                let challenge = logins.challenge(tenant);
                logins.open(tenant, device, &challenge).expect("a session")
            })
            .collect();
        assert_eq!(logins.device(tenant, &names[0]), None);
        assert_eq!(logins.device(tenant, &names[1]), Some(device));
    }
}
