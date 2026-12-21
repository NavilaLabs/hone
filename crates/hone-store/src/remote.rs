use std::convert::Infallible;
use std::fs::File as LockFile;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::thread::JoinHandle;
use std::time::Duration;

use hone_protocol::{Hash, Id};
use tokio::sync::{Notify, watch};

use crate::api::{Access, Api, Failure, Reading};
use crate::file::File;
use crate::port::{
    Batch, Effect, EventStore, Outcome, Page, Position, Revision, Selection, StoreError, Unsettled,
};

/// How often a process looks for what other processes on this machine did.
const LOOK: Duration = Duration::from_millis(100);
const SHORTEST_PAUSE: Duration = Duration::from_millis(250);
const LONGEST_PAUSE: Duration = Duration::from_secs(10);

/// How a [`Remote`] stands with its server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connection {
    /// The copy has caught up with the server, and events come and go.
    Online,
    /// Nothing comes or goes for the reason given, and it is tried again.
    Offline(String),
    /// The server does not know the device, or lets it in no more: it was never requested, is
    /// revoked, or its account is deactivated. What the file holds stays, own events still wait.
    TurnedAway,
    /// Another process on this machine exchanges events through the same file.
    Elsewhere,
}

/// A copy, in one file, of what a device may read of a history on a server.
///
/// Works without a connection too: reading reads the copy, and submitted events wait in the file.
/// A thread exchanges events with the server until the value is dropped. Several processes may
/// use one file; one of them at a time exchanges.
pub struct Remote {
    shared: Arc<Shared>,
    runtime: tokio::runtime::Handle,
    stop: watch::Sender<bool>,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    file: File,
    lock: PathBuf,
    api: Api,
    connection: Mutex<Connection>,
    /// Something is there to be sent.
    outgoing: Notify,
}

enum Trouble {
    Server(Failure),
    Store(StoreError),
}

impl From<Failure> for Trouble {
    fn from(failure: Failure) -> Self {
        Self::Server(failure)
    }
}

impl From<StoreError> for Trouble {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl Remote {
    /// Opens the copy in a file, creating an empty one where there is none. It needs no
    /// connection.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be used, belongs to another tenant, or gives its positions
    /// itself.
    pub fn open(path: &Path, access: Access) -> Result<Self, StoreError> {
        let storage = |error: std::io::Error| StoreError::Storage(error.to_string());
        let file = File::open(path)?;
        file.follow(access.tenant)?;
        let mut lock = path.as_os_str().to_owned();
        lock.push("-sync");
        let shared = Arc::new(Shared {
            file,
            lock: lock.into(),
            api: Api::new(access).map_err(StoreError::Storage)?,
            connection: Mutex::new(not_connected_yet()),
            outgoing: Notify::new(),
        });
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(storage)?;
        let handle = runtime.handle().clone();
        let (stop, mut stopped) = watch::channel(false);
        let exchanged = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("hone-sync".into())
            .spawn(move || {
                runtime.block_on(async {
                    tokio::select! {
                        () = exchanged.run() => {}
                        _ = stopped.wait_for(|stopped| *stopped) => {}
                    }
                });
            })
            .map_err(storage)?;
        Ok(Self {
            shared,
            runtime: handle,
            stop,
            thread: Some(thread),
        })
    }

    /// How this process stands with the server.
    #[must_use]
    pub fn connection(&self) -> Connection {
        self.shared.connection().clone()
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl EventStore for Remote {
    fn submit(&self, batch: &Batch) -> Result<Outcome, StoreError> {
        let outcome = self.shared.file.enqueue(batch)?;
        self.shared.outgoing.notify_one();
        Ok(outcome)
    }

    fn unsettled(&self) -> Result<Vec<Unsettled>, StoreError> {
        self.shared.file.unsettled()
    }

    fn dismiss(&self, event: Id) -> Result<(), StoreError> {
        self.shared.file.dismiss(event)
    }

    fn read(
        &self,
        selection: &Selection,
        after: Position,
        limit: usize,
    ) -> Result<Page, StoreError> {
        self.shared.file.read(selection, after, limit)
    }

    fn wait(&self, seen: Revision, timeout: Duration) -> Result<Revision, StoreError> {
        self.shared.file.wait(seen, timeout)
    }

    fn apply(&self, effect: &Effect) -> Result<(), StoreError> {
        self.shared.file.apply(effect)
    }

    fn content(&self, hash: &Hash) -> Result<Option<Vec<u8>>, StoreError> {
        if let Some(found) = self.shared.file.content(hash)? {
            return Ok(Some(found));
        }
        let (answer, answered) = mpsc::channel();
        let (shared, hash) = (Arc::clone(&self.shared), *hash);
        self.runtime.spawn(async move {
            let _ = answer.send(shared.api.content(hash).await);
        });
        let unreachable = |message: String| StoreError::Unreachable(message);
        let content = answered
            .recv()
            .map_err(|_| unreachable("the connection ended".into()))?
            .map_err(|failure| unreachable(failure.to_string()))?;
        if let Some(content) = &content {
            self.shared.file.settle_content(content)?;
        }
        Ok(content)
    }

    fn keep(&self, content: &[u8]) -> Result<Hash, StoreError> {
        let hash = self.shared.file.keep(content)?;
        self.shared.outgoing.notify_one();
        Ok(hash)
    }
}

impl Shared {
    fn connection(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    async fn run(&self) {
        let _turn = self.turn().await;
        let mut pause = SHORTEST_PAUSE;
        loop {
            let trouble = self.exchange().await;
            let was_online = *self.connection() == Connection::Online;
            *self.connection() = match trouble {
                Trouble::Server(Failure::TurnedAway) => Connection::TurnedAway,
                Trouble::Server(failure) => Connection::Offline(failure.to_string()),
                Trouble::Store(error) => Connection::Offline(error.to_string()),
            };
            pause = if was_online {
                SHORTEST_PAUSE
            } else {
                (pause * 2).min(LONGEST_PAUSE)
            };
            tokio::select! {
                () = tokio::time::sleep(pause) => {}
                () = self.outgoing.notified() => {}
            }
        }
    }

    /// Waits until this process is the one that exchanges events. The lock ends with the process,
    /// however it ends.
    async fn turn(&self) -> LockFile {
        loop {
            let waiting = match private(&self.lock) {
                Ok(file) if file.try_lock().is_ok() => {
                    *self.connection() = not_connected_yet();
                    return file;
                }
                Ok(_) => Connection::Elsewhere,
                Err(error) => Connection::Offline(format!("{}: {error}", self.lock.display())),
            };
            *self.connection() = waiting;
            tokio::time::sleep(LOOK).await;
        }
    }

    /// Exchanges events until something goes wrong.
    async fn exchange(&self) -> Trouble {
        // A device the server does not know yet cannot log in, but it can ask. Nothing else is
        // sent before the server has shown that it continues the history of the copy.
        for beginning in [self.ask().await, self.fetch_once().await] {
            if let Err(trouble) = beginning {
                return trouble;
            }
        }
        let ended = tokio::try_join!(self.fetch(), self.send());
        let Err(trouble) = ended;
        trouble
    }

    async fn ask(&self) -> Result<(), Trouble> {
        while let Some((number, batch)) = self.file.next_batch()? {
            if !is_request(&batch) {
                break;
            }
            let outcome = self.api.request(&batch.events[0]).await?;
            self.file.settle(number, &outcome)?;
        }
        Ok(())
    }

    async fn fetch(&self) -> Result<Infallible, Trouble> {
        loop {
            self.fetch_once().await?;
        }
    }

    /// Takes one answer of the server into the copy.
    async fn fetch_once(&self) -> Result<(), Trouble> {
        if let Some((scopes, after)) = self.file.missing()? {
            match self.read(&scopes, after, false).await {
                Ok(reading) => {
                    let Reading { page, readable } = reading;
                    self.file.collect(&scopes, &readable, &page)?;
                    return Ok(());
                }
                // One of the scopes is not readable any more; the next answer says which.
                Err(Trouble::Server(Failure::Declined(code, _))) if code == "not-allowed" => {}
                Err(trouble) => return Err(trouble),
            }
            let after = self.file.through()?;
            let reading = self.read(&Selection::All, after, false).await?;
            self.file.regard(&reading.readable)?;
            return Ok(());
        }
        let after = self.file.through()?;
        // Until the copy has caught up, every answer comes at once.
        let wait = *self.connection() == Connection::Online;
        let Reading { page, readable } = self.read(&Selection::All, after, wait).await?;
        if self.file.receive(&readable, &page)? && page.through == after {
            *self.connection() = Connection::Online;
        }
        Ok(())
    }

    async fn read(
        &self,
        scopes: &Selection,
        after: Position,
        wait: bool,
    ) -> Result<Reading, Trouble> {
        let latest = self.file.latest()?;
        Ok(self.api.read(scopes, after, latest, wait).await?)
    }

    async fn send(&self) -> Result<Infallible, Trouble> {
        loop {
            // Content goes first, so that an event never names what the server lacks.
            if let Some(content) = self.file.next_content()? {
                if self
                    .allowed(self.api.keep(content.clone()).await)
                    .await?
                    .is_some()
                {
                    self.file.settle_content(&content)?;
                }
            } else if let Some((number, batch)) = self.file.next_batch()? {
                let answer = if is_request(&batch) {
                    self.api.request(&batch.events[0]).await
                } else {
                    self.api.submit(&batch).await
                };
                if let Some(outcome) = self.allowed(answer).await? {
                    self.file.settle(number, &outcome)?;
                }
            } else {
                tokio::select! {
                    () = tokio::time::sleep(LOOK) => {}
                    () = self.outgoing.notified() => {}
                }
            }
        }
    }

    /// The answer to something a device may do only once it is certified. Until then it waits.
    async fn allowed<T>(&self, answer: Result<T, Failure>) -> Result<Option<T>, Failure> {
        match answer {
            Ok(answer) => Ok(Some(answer)),
            Err(Failure::Declined(code, _)) if code == "not-allowed" => {
                tokio::time::sleep(SHORTEST_PAUSE * 4).await;
                Ok(None)
            }
            Err(failure) => Err(failure),
        }
    }
}

fn not_connected_yet() -> Connection {
    Connection::Offline("not connected yet".into())
}

fn is_request(batch: &Batch) -> bool {
    batch.condition.is_none()
        && matches!(&batch.events[..], [event] if event.event_type() == "device.requested")
}

fn private(path: &Path) -> std::io::Result<LockFile> {
    let mut options = std::fs::OpenOptions::new();
    options.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
