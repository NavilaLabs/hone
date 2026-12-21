use std::path::Path;
use std::time::Duration;

use hone_protocol::{Hash, Id, Time};

use crate::file::File;
use crate::port::{
    Batch, Effect, EventStore, Outcome, Page, Position, Revision, Selection, StoreError, Unsettled,
};

/// A history in one file that assigns the positions itself.
pub struct Local {
    file: File,
}

impl Local {
    /// Opens the history in a file, creating an empty one where there is none.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be used, is no history, or was handed over to a server.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let file = File::open(path)?;
        if file.is_replica()? {
            return Err(StoreError::HandedOver);
        }
        Ok(Self { file })
    }
}

impl EventStore for Local {
    fn submit(&self, batch: &Batch) -> Result<Outcome, StoreError> {
        self.file.append(batch, Time::now())
    }

    fn unsettled(&self) -> Result<Vec<Unsettled>, StoreError> {
        Ok(Vec::new())
    }

    fn dismiss(&self, _event: Id) -> Result<(), StoreError> {
        Ok(())
    }

    fn read(
        &self,
        selection: &Selection,
        after: Position,
        limit: usize,
    ) -> Result<Page, StoreError> {
        self.file.read(selection, after, limit)
    }

    fn wait(&self, seen: Revision, timeout: Duration) -> Result<Revision, StoreError> {
        self.file.wait(seen, timeout)
    }

    fn apply(&self, effect: &Effect) -> Result<(), StoreError> {
        self.file.apply(effect)
    }

    fn content(&self, hash: &Hash) -> Result<Option<Vec<u8>>, StoreError> {
        self.file.content(hash)
    }

    fn keep(&self, content: &[u8]) -> Result<Hash, StoreError> {
        self.file.keep(content)
    }
}
