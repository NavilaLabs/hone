use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use hone_protocol::{Event, Hash, Id, canonical_json, parse_json};
use reqwest::{Method, StatusCode, redirect};
use serde_json::{Value, json};
use tokio::sync::Mutex;

use crate::port::{Batch, Outcome, Page, Position, Refusal, Selection};
use crate::wire;

const CONNECTING: Duration = Duration::from_secs(10);
/// How long the server may hold back an answer when nothing is new.
const LONGEST_WAIT: Duration = Duration::from_secs(30);
/// How long an answer may take beyond that.
const ANSWERING: Duration = Duration::from_secs(60);

type Sign = dyn Fn(&[u8]) -> String + Send + Sync;

/// How a device reaches its tenant on a server.
#[derive(Clone)]
pub struct Access {
    /// The address of the server, exactly as its configuration names it.
    pub server: String,
    /// The tenant.
    pub tenant: Id,
    /// The device.
    pub device: Id,
    /// Signs a message with the device key and returns the signature in the Base64 of the
    /// protocol.
    pub sign: Arc<Sign>,
}

/// Why a request brought no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Failure {
    /// No answer of a hone server came.
    Unreachable(String),
    /// The server does not know the device or lets it in no more.
    TurnedAway,
    /// The server declined with a code and a message.
    Declined(String, String),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(message) => formatter.write_str(message),
            Self::TurnedAway => formatter.write_str("the server does not let this device in"),
            Self::Declined(code, message) => write!(formatter, "{code}: {message}"),
        }
    }
}

pub(crate) struct Reading {
    pub(crate) page: Page,
    pub(crate) readable: Selection,
}

/// Requests that need no login.
pub(crate) struct Http {
    client: reqwest::Client,
    server: String,
    tenant: Id,
}

impl Http {
    pub(crate) fn new(server: &str, tenant: Id) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .connect_timeout(CONNECTING)
            .timeout(LONGEST_WAIT + ANSWERING)
            // A signature counts for one server only, and so does what is sent to it.
            .redirect(redirect::Policy::none())
            .build()
            .map_err(|error| error.to_string())?;
        Ok(Self {
            client,
            server: server.to_owned(),
            tenant,
        })
    }

    pub(crate) async fn send(
        &self,
        method: Method,
        path: &str,
        headers: &[(&str, String)],
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Failure> {
        let mut request = self
            .client
            .request(method, format!("{}{path}", self.server));
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let unreachable = |error: reqwest::Error| {
            let mut message = error.to_string();
            let mut source = std::error::Error::source(&error);
            while let Some(cause) = source {
                message = format!("{message}: {cause}");
                source = cause.source();
            }
            Failure::Unreachable(message)
        };
        let response = request.body(body).send().await.map_err(unreachable)?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(unreachable)?.to_vec();
        if status == StatusCode::OK {
            return Ok(bytes);
        }
        // A proxy in front of the server answers too; only the server's own words count.
        let answer = parse_json(&bytes).unwrap_or_default();
        match (answer["error"].as_str(), answer["message"].as_str()) {
            (Some("login-needed"), _) if status == StatusCode::UNAUTHORIZED => {
                Err(Failure::TurnedAway)
            }
            (Some(code), Some(message)) if status.is_client_error() => {
                Err(Failure::Declined(code.to_owned(), message.to_owned()))
            }
            _ => Err(Failure::Unreachable(format!("the server answers {status}"))),
        }
    }

    pub(crate) fn path(&self, end: &str) -> String {
        format!("/v1/tenants/{}/{end}", self.tenant)
    }

    pub(crate) async fn json(
        &self,
        method: Method,
        end: &str,
        body: Vec<u8>,
    ) -> Result<Value, Failure> {
        parsed(&self.send(method, &self.path(end), &[], body).await?)
    }
}

fn parsed(bytes: &[u8]) -> Result<Value, Failure> {
    parse_json(bytes).map_err(misunderstood)
}

fn misunderstood(error: impl std::fmt::Display) -> Failure {
    Failure::Unreachable(format!("the server's answer is not understood: {error}"))
}

struct Session {
    name: String,
    number: AtomicU64,
}

/// The requests of one device, which logs in when it has to.
pub(crate) struct Api {
    http: Http,
    access: Access,
    session: Mutex<Option<Arc<Session>>>,
}

impl Api {
    pub(crate) fn new(access: Access) -> Result<Self, String> {
        Ok(Self {
            http: Http::new(&access.server, access.tenant)?,
            access,
            session: Mutex::new(None),
        })
    }

    async fn log_in(&self) -> Result<Session, Failure> {
        let answer = self
            .http
            .json(Method::POST, "challenge", b"{}".to_vec())
            .await?;
        let challenge = answer["challenge"]
            .as_str()
            .ok_or_else(|| misunderstood("no challenge"))?;
        let Access {
            server,
            tenant,
            device,
            sign,
        } = &self.access;
        let message = wire::login_message(server, *tenant, *device, challenge);
        let body = json!({
            "device": device.to_string(),
            "challenge": challenge,
            "signature": sign(&message),
        });
        let body = body.to_string().into_bytes();
        let answer = self.http.json(Method::POST, "session", body).await?;
        let name = answer["session"]
            .as_str()
            .ok_or_else(|| misunderstood("no session"))?;
        Ok(Session {
            name: name.to_owned(),
            number: AtomicU64::new(1),
        })
    }

    /// The session in use, or a new one where there is none but `ended`.
    async fn session(&self, ended: Option<&Arc<Session>>) -> Result<Arc<Session>, Failure> {
        let mut current = self.session.lock().await;
        if let Some(session) = current.as_ref()
            && ended.is_none_or(|ended| !Arc::ptr_eq(ended, session))
        {
            return Ok(Arc::clone(session));
        }
        *current = None;
        let session = Arc::new(self.log_in().await?);
        *current = Some(Arc::clone(&session));
        Ok(session)
    }

    async fn signed(&self, method: Method, end: &str, body: Vec<u8>) -> Result<Vec<u8>, Failure> {
        let mut session = self.session(None).await?;
        let result = self
            .in_session(&session, method.clone(), end, body.clone())
            .await;
        if result != Err(Failure::TurnedAway) {
            return result;
        }
        // The session may only be over.
        session = self.session(Some(&session)).await?;
        self.in_session(&session, method, end, body).await
    }

    async fn in_session(
        &self,
        session: &Session,
        method: Method,
        end: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Failure> {
        let number = session.number.fetch_add(1, Ordering::Relaxed);
        let path = self.http.path(end);
        let message = wire::request_message(
            &self.access.server,
            &session.name,
            number,
            method.as_str(),
            &path,
            &body,
        );
        let headers = [
            ("hone-session", session.name.clone()),
            ("hone-number", number.to_string()),
            ("hone-signature", (self.access.sign)(&message)),
        ];
        self.http.send(method, &path, &headers, body).await
    }

    /// Reads scopes after a position. The server declines where it has another record at the
    /// position of `latest`. Where nothing is new, it may wait before it answers.
    pub(crate) async fn read(
        &self,
        scopes: &Selection,
        after: Position,
        latest: Option<(Position, Hash)>,
        wait: bool,
    ) -> Result<Reading, Failure> {
        let mut body = json!({ "after": after });
        if let Some((position, hash)) = latest {
            body["latest"] = json!({ "position": position, "hash": hash.to_string() });
        }
        if wait {
            body["wait"] = json!(LONGEST_WAIT.as_secs());
        }
        if *scopes != Selection::All {
            body["scopes"] = wire::from_selection(scopes);
        }
        let body = body.to_string().into_bytes();
        let answer = parsed(&self.signed(Method::POST, "read", body).await?)?;
        let page = wire::to_page(&answer).map_err(misunderstood)?;
        let first = page.records.first().map(|record| record.position);
        if page.through < after || first.is_some_and(|first| first <= after) {
            return Err(misunderstood(
                "the page starts before the position asked for",
            ));
        }
        let readable = wire::to_selection(&answer["readable"]).map_err(misunderstood)?;
        Ok(Reading { page, readable })
    }

    pub(crate) async fn submit(&self, batch: &Batch) -> Result<Outcome, Failure> {
        let body = canonical_json(&wire::from_batch(batch)).into_bytes();
        let answer = parsed(&self.signed(Method::POST, "submit", body).await?)?;
        outcome(&answer, batch)
    }

    /// Submits the request of this device to be certified, which needs no login. The server takes
    /// it only when it is valid.
    pub(crate) async fn request(&self, request: &Event) -> Result<Outcome, Failure> {
        let batch = Batch {
            events: vec![request.clone()],
            condition: None,
        };
        let body = canonical_json(&wire::from_batch(&batch)).into_bytes();
        match self.http.json(Method::POST, "request", body).await {
            Ok(answer) => outcome(&answer, &batch),
            Err(Failure::Declined(code, _)) if code == "rejected" => {
                Ok(Outcome::Refused(Refusal::NotAllowed(request.id())))
            }
            Err(failure) => Err(failure),
        }
    }

    pub(crate) async fn keep(&self, content: Vec<u8>) -> Result<(), Failure> {
        self.signed(Method::POST, "content", content)
            .await
            .map(drop)
    }

    pub(crate) async fn content(&self, hash: Hash) -> Result<Option<Vec<u8>>, Failure> {
        let end = format!("content/{hash}");
        match self.signed(Method::GET, &end, Vec::new()).await {
            Ok(content) if Hash::of(&content) == hash => Ok(Some(content)),
            Ok(_) => Err(misunderstood("the content has another hash")),
            Err(Failure::Declined(code, _)) if code == "not-found" => Ok(None),
            Err(failure) => Err(failure),
        }
    }
}

fn outcome(answer: &Value, batch: &Batch) -> Result<Outcome, Failure> {
    match wire::to_outcome(answer).map_err(misunderstood)? {
        Outcome::Positioned(positions) if positions.len() != batch.events.len() => {
            Err(misunderstood("a position for every event is expected"))
        }
        outcome => Ok(outcome),
    }
}
