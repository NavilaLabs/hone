use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use hone_node::{Node, View};
use hone_protocol::{Hash, Id, Scope};
use hone_store::{Arrival, EventStore, Local, Selection, StoreError};

use crate::tenants::Tenants;

const PAGE: usize = 100;

/// The histories on their way to this server. They live beside the tenants until they are
/// complete and judged; one that never completes is replaced by the next announcement.
#[derive(Default)]
pub(crate) struct Arrivals {
    expected: Mutex<HashMap<Id, Expected>>,
}

struct Expected {
    announcement: Hash,
    parts: Vec<Hash>,
    taken: usize,
    arrival: Arrival,
}

/// How far a history has come.
pub(crate) enum Progress {
    /// The part to send next, counted from 0.
    Missing(usize),
    /// The server has the whole history.
    Complete,
    /// No such part was announced.
    Unexpected,
    /// The server has another history of the tenant.
    Exists,
    /// The history is none this server can continue.
    Rejected(String),
}

impl Arrivals {
    /// Expects a history, or says how far it has come where it was announced before.
    pub(crate) fn announce(
        &self,
        tenants: &Tenants,
        tenant: Id,
        announcement: Hash,
        parts: Vec<Hash>,
    ) -> Result<Progress, StoreError> {
        let mut expected = self.expected.lock().unwrap_or_else(PoisonError::into_inner);
        let path = tenants.path(tenant);
        if path.exists() {
            return Ok(if Arrival::origin(&path)? == Some(announcement) {
                Progress::Complete
            } else {
                Progress::Exists
            });
        }
        if parts.is_empty() {
            return Ok(Progress::Rejected("the history is empty".into()));
        }
        if let Some(known) = expected.get(&tenant)
            && known.announcement == announcement
        {
            return Ok(Progress::Missing(known.taken));
        }
        expected.remove(&tenant);
        let arriving = arriving(&path);
        remove(&arriving)?;
        let arrival = Arrival::begin(&arriving, tenant, announcement)?;
        expected.insert(
            tenant,
            Expected {
                announcement,
                parts,
                taken: 0,
                arrival,
            },
        );
        Ok(Progress::Missing(0))
    }

    /// Takes the next part. The last one makes the tenant available.
    pub(crate) fn take(
        &self,
        tenants: &Tenants,
        tenant: Id,
        part: &[u8],
    ) -> Result<Progress, StoreError> {
        let mut expected = self.expected.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(known) = expected.get_mut(&tenant) else {
            return Ok(Progress::Unexpected);
        };
        let hash = Hash::of(part);
        if known.parts[..known.taken].contains(&hash) {
            return Ok(Progress::Missing(known.taken));
        }
        if known.parts[known.taken] != hash {
            return Ok(Progress::Unexpected);
        }
        let path = tenants.path(tenant);
        if let Err(message) = known.arrival.take(part)? {
            expected.remove(&tenant);
            remove(&arriving(&path))?;
            return Ok(Progress::Rejected(message));
        }
        known.taken += 1;
        if known.taken < known.parts.len() {
            return Ok(Progress::Missing(known.taken));
        }
        // The file is closed before it is judged, checked, and moved to its place.
        expected.remove(&tenant);
        let arriving = arriving(&path);
        if let Err(message) = check(&arriving, tenant)? {
            remove(&arriving)?;
            return Ok(Progress::Rejected(message));
        }
        place(&arriving, &path).map_err(|error| StoreError::Storage(error.to_string()))?;
        Ok(Progress::Complete)
    }
}

fn arriving(path: &Path) -> PathBuf {
    path.with_extension("arriving")
}

fn remove(path: &Path) -> Result<(), StoreError> {
    for end in ["", "-wal", "-shm"] {
        let mut file = path.as_os_str().to_owned();
        file.push(end);
        match std::fs::remove_file(&file) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(StoreError::Storage(error.to_string()));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Judges the history and says what makes it unfit to be continued. Rejected events are no
/// reason: they belong to the history. An event may only be missing where it was deleted.
fn check(path: &Path, tenant: Id) -> Result<Result<(), String>, StoreError> {
    let store: Arc<dyn EventStore> = Arc::new(Local::open(path)?);
    let mut node = Node::new(Arc::clone(&store), View::Whole);
    node.advance()?;
    if node.tenant() != Some(tenant) {
        let verdict = node.verdict(1).map(ToString::to_string);
        return Ok(Err(format!(
            "the first event creates no tenant: {}",
            verdict.unwrap_or_default()
        )));
    }
    if let Some(version) = node.stopped_at() {
        return Ok(Err(format!(
            "this server does not judge version {version} of the protocol"
        )));
    }
    let deleted = |scope: Scope| {
        let layer = match scope {
            Scope::Layer(layer) => Some(layer),
            other => other.project(),
        };
        layer
            .and_then(|layer| node.layer(layer))
            .is_some_and(|state| state["deleted"] == true)
    };
    let mut after = 0;
    loop {
        let page = store.read(&Selection::All, after, PAGE)?;
        for record in &page.records {
            if record.event.is_none() && !deleted(record.scope) {
                return Ok(Err(format!(
                    "the event at position {} is missing, and nothing deleted it",
                    record.position
                )));
            }
        }
        if page.records.len() < PAGE {
            return Ok(Ok(()));
        }
        after = page.through;
    }
}

/// Gives a closed file its name, so that a power failure leaves it whole at one of the two.
fn place(from: &Path, to: &Path) -> std::io::Result<()> {
    // Closing empties and removes the write-ahead log. Records left in it would be lost.
    if from.with_extension("arriving-wal").exists() {
        return Err(std::io::Error::other("the history is still in use"));
    }
    std::fs::rename(from, to)?;
    #[cfg(unix)]
    if let Some(directory) = to.parent() {
        std::fs::File::open(directory)?.sync_all()?;
    }
    Ok(())
}
