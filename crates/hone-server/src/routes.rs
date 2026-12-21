use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::request::Parts;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use hone_node::{Verdict, signer, verify_device};
use hone_protocol::{Hash, Id, parse_json};
use hone_store::{EventStore, Outcome, StoreError, wire};
use serde_json::{Value, json};
use tokio::sync::watch;

use crate::arrivals::{Arrivals, Progress};
use crate::config::Config;
use crate::login::Logins;
use crate::tenants::{Tenant, Tenants};

const LARGEST_REQUEST: usize = 16 * 1024 * 1024;
const LONGEST_WAIT: u64 = 30;

struct Server {
    config: Config,
    tenants: Tenants,
    arrivals: Arrivals,
    logins: Logins,
    stopped: watch::Receiver<bool>,
}

type Answer = Result<Response, Failure>;

/// A request that is not served, with a code for programs and a message for people.
struct Failure(StatusCode, &'static str, String);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let body = json!({ "error": self.1, "message": self.2 });
        (self.0, axum::Json(body)).into_response()
    }
}

impl From<StoreError> for Failure {
    fn from(error: StoreError) -> Self {
        eprintln!("{error}");
        let message = "the server cannot use its files".into();
        Self(StatusCode::INTERNAL_SERVER_ERROR, "storage", message)
    }
}

fn malformed(message: impl Into<String>) -> Failure {
    Failure(StatusCode::BAD_REQUEST, "malformed", message.into())
}

fn login_needed() -> Failure {
    let message = "log in with a device that is not revoked".into();
    Failure(StatusCode::UNAUTHORIZED, "login-needed", message)
}

fn not_allowed(message: &str) -> Failure {
    Failure(StatusCode::FORBIDDEN, "not-allowed", message.into())
}

fn not_found() -> Failure {
    let message = "the server has nothing here".into();
    Failure(StatusCode::NOT_FOUND, "not-found", message)
}

pub(crate) async fn serve(
    config: Config,
    listener: tokio::net::TcpListener,
    mut stopped: watch::Receiver<bool>,
) -> std::io::Result<()> {
    let server = Arc::new(Server {
        tenants: Tenants::new(config.data.clone()),
        arrivals: Arrivals::default(),
        logins: Logins::new(),
        stopped: stopped.clone(),
        config,
    });
    let routes = Router::new()
        .route("/v1/tenants/{tenant}/history", post(announce).put(arrive))
        .route("/v1/tenants/{tenant}/challenge", post(challenge))
        .route("/v1/tenants/{tenant}/session", post(log_in))
        .route("/v1/tenants/{tenant}/request", post(request))
        .route("/v1/tenants/{tenant}/submit", post(submit))
        .route("/v1/tenants/{tenant}/read", post(read))
        .route("/v1/tenants/{tenant}/content", post(keep))
        .route("/v1/tenants/{tenant}/content/{hash}", get(content))
        .fallback(async || not_found())
        .layer(DefaultBodyLimit::max(LARGEST_REQUEST))
        .with_state(server);
    axum::serve(listener, routes)
        .with_graceful_shutdown(async move {
            let _ = stopped.wait_for(|stopped| *stopped).await;
        })
        .await
}

/// Runs work that waits for the disk or for its turn.
async fn blocking(work: impl FnOnce() -> Answer + Send + 'static) -> Answer {
    tokio::task::spawn_blocking(work).await.unwrap_or_else(|_| {
        let message = "the server failed".into();
        Err(Failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "failed",
            message,
        ))
    })
}

fn answer(value: Value) -> Answer {
    Ok(axum::Json(value).into_response())
}

fn judged(result: Result<Outcome, Verdict>) -> Answer {
    match result {
        Ok(outcome) => answer(wire::from_outcome(&outcome)),
        Err(verdict) => Err(Failure(
            StatusCode::UNPROCESSABLE_ENTITY,
            "rejected",
            verdict.to_string(),
        )),
    }
}

impl Server {
    fn tenant(&self, name: &str) -> Result<(Id, Arc<Tenant>), Failure> {
        let id: Id = name.parse().map_err(|_| not_found())?;
        let tenant = self.tenants.find(id)?.ok_or_else(not_found)?;
        Ok((id, tenant))
    }

    /// The tenant and the device of a request, which the device signed.
    fn sender(
        &self,
        name: &str,
        request: &Parts,
        body: &[u8],
    ) -> Result<(Arc<Tenant>, Sender), Failure> {
        let (id, tenant) = self.tenant(name)?;
        let header = |name: &str| request.headers.get(name)?.to_str().ok();
        let sender = || {
            let session = header("hone-session")?;
            let number = header("hone-number")?.parse().ok()?;
            Some((
                session,
                number,
                header("hone-signature")?,
                self.logins.device(id, session)?,
            ))
        };
        let (session, number, signature, device) = sender().ok_or_else(login_needed)?;
        let known = tenant.device(device)?.ok_or_else(login_needed)?;
        let message = wire::request_message(
            &self.config.url,
            session,
            number,
            request.method.as_str(),
            request.uri.path(),
            body,
        );
        if verify_device(&known.key, &message, signature) && self.logins.count(session, number) {
            let certified = known.certified;
            Ok((tenant, Sender { device, certified }))
        } else {
            Err(login_needed())
        }
    }

    fn certified_sender(
        &self,
        name: &str,
        request: &Parts,
        body: &[u8],
    ) -> Result<Arc<Tenant>, Failure> {
        let (tenant, sender) = self.sender(name, request, body)?;
        if sender.certified {
            Ok(tenant)
        } else {
            Err(not_allowed("the device is not certified"))
        }
    }
}

struct Sender {
    device: Id,
    certified: bool,
}

fn body(bytes: &Bytes) -> Result<Value, Failure> {
    parse_json(bytes).map_err(|error| malformed(error.to_string()))
}

fn single_event(value: &Value) -> Result<hone_protocol::Event, Failure> {
    let mut batch = wire::to_batch(value).map_err(malformed)?;
    if batch.events.len() != 1 || batch.condition.is_some() {
        return Err(malformed("one event is expected, without a condition"));
    }
    Ok(batch.events.remove(0))
}

fn text<'a>(value: &'a Value, member: &str) -> Result<&'a str, Failure> {
    let found = value.get(member).and_then(Value::as_str);
    found.ok_or_else(|| malformed(format!("`{member}` is missing or no text")))
}

/// Announces a history that is to move here, signed by a key that may create tenants.
async fn announce(
    State(server): State<Arc<Server>>,
    Path(tenant): Path<String>,
    bytes: Bytes,
) -> Answer {
    blocking(move || {
        let tenant: Id = tenant.parse().map_err(|_| not_found())?;
        let body = body(&bytes)?;
        let parts = wire::to_parts(&body).map_err(malformed)?;
        let message = wire::history_message(&server.config.url, tenant, &parts);
        let key = signer(&body["signature"], &message);
        if !key.is_some_and(|key| server.config.creators.contains(&key)) {
            return Err(not_allowed("this SSH key may not create a tenant here"));
        }
        let announcement = Hash::of(&message);
        arrived(
            server
                .arrivals
                .announce(&server.tenants, tenant, announcement, parts)?,
        )
    })
    .await
}

/// Takes the next part of an announced history. Whoever sends it, the announcement names it.
async fn arrive(
    State(server): State<Arc<Server>>,
    Path(tenant): Path<String>,
    bytes: Bytes,
) -> Answer {
    blocking(move || {
        let tenant: Id = tenant.parse().map_err(|_| not_found())?;
        arrived(server.arrivals.take(&server.tenants, tenant, &bytes)?)
    })
    .await
}

fn arrived(progress: Progress) -> Answer {
    match progress {
        Progress::Missing(part) => answer(json!({ "missing": part })),
        Progress::Complete => answer(json!({ "complete": true })),
        Progress::Unexpected => Err(not_found()),
        Progress::Exists => Err(Failure(
            StatusCode::CONFLICT,
            "tenant-exists",
            "the server has another history of this tenant".into(),
        )),
        Progress::Rejected(message) => Err(Failure(
            StatusCode::UNPROCESSABLE_ENTITY,
            "rejected",
            message,
        )),
    }
}

async fn challenge(State(server): State<Arc<Server>>, Path(tenant): Path<String>) -> Answer {
    blocking(move || {
        let (id, _) = server.tenant(&tenant)?;
        answer(json!({ "challenge": server.logins.challenge(id) }))
    })
    .await
}

async fn log_in(
    State(server): State<Arc<Server>>,
    Path(tenant): Path<String>,
    bytes: Bytes,
) -> Answer {
    blocking(move || {
        let (id, tenant) = server.tenant(&tenant)?;
        let body = body(&bytes)?;
        let challenge = text(&body, "challenge")?;
        let device: Id = text(&body, "device")?
            .parse()
            .map_err(|_| malformed("`device` is no ID"))?;
        if !server.logins.is_open(id, challenge) {
            return Err(login_needed());
        }
        let known = tenant.device(device)?.ok_or_else(login_needed)?;
        let message = wire::login_message(&server.config.url, id, device, challenge);
        if !verify_device(&known.key, &message, text(&body, "signature")?) {
            return Err(login_needed());
        }
        let session = server
            .logins
            .open(id, device, challenge)
            .ok_or_else(login_needed)?;
        answer(json!({ "session": session, "certified": known.certified }))
    })
    .await
}

async fn request(
    State(server): State<Arc<Server>>,
    Path(tenant): Path<String>,
    bytes: Bytes,
) -> Answer {
    blocking(move || {
        let (_, tenant) = server.tenant(&tenant)?;
        let event = single_event(&body(&bytes)?)?;
        if event.event_type() != "device.requested" {
            return Err(not_allowed("without a session a device can only request"));
        }
        judged(tenant.request(event)?)
    })
    .await
}

async fn submit(
    State(server): State<Arc<Server>>,
    Path(tenant): Path<String>,
    parts: Parts,
    bytes: Bytes,
) -> Answer {
    blocking(move || {
        let (tenant, sender) = server.sender(&tenant, &parts, &bytes)?;
        let batch = wire::to_batch(&body(&bytes)?).map_err(malformed)?;
        let outcome = tenant.submit(sender.device, batch)?;
        let outcome = outcome.ok_or_else(|| not_allowed("the device may not write"))?;
        answer(wire::from_outcome(&outcome))
    })
    .await
}

/// Answers at once where there are records, otherwise when more is judged or the time is over.
async fn read(
    State(server): State<Arc<Server>>,
    Path(name): Path<String>,
    parts: Parts,
    bytes: Bytes,
) -> Answer {
    let signed = Arc::clone(&server);
    // Judges what is not judged yet, too, so that waiting starts from the present.
    let sender = tokio::task::spawn_blocking(move || {
        let (tenant, sender) = signed.sender(&name, &parts, &bytes)?;
        let body = body(&bytes)?;
        if let Some(latest) = body.get("latest") {
            continues(&tenant, latest)?;
        }
        Ok::<_, Failure>((tenant, sender.device, body))
    });
    let (tenant, device, body) = sender.await.map_err(|_| login_needed())??;
    let number = |member: &str, otherwise: u64| match body.get(member) {
        None => Ok(otherwise),
        Some(value) => value
            .as_u64()
            .ok_or_else(|| malformed(format!("`{member}` is no number"))),
    };
    let after = number("after", 0)?;
    let limit = usize::try_from(number("limit", u64::MAX)?).unwrap_or(usize::MAX);
    let wait = Duration::from_secs(number("wait", 0)?.min(LONGEST_WAIT));
    let scopes = wire::to_selection(&body["scopes"]).map_err(malformed)?;
    let mut judged = tenant.judged();
    let mut stopped = server.stopped.clone();
    if wait > Duration::ZERO {
        let more = judged.wait_for(|through| *through > after);
        tokio::select! {
            _ = more => {}
            _ = stopped.wait_for(|stopped| *stopped) => {}
            () = tokio::time::sleep(wait) => {}
        }
    }
    blocking(move || {
        // The device may have been revoked while it waited.
        if tenant.device(device)?.is_none() {
            return Err(login_needed());
        }
        let reading = tenant
            .read(device, &scopes, after, limit)?
            .ok_or_else(|| not_allowed("the account may not read a scope"))?;
        let mut value = wire::from_page(&reading.page);
        value["readable"] = wire::from_selection(&reading.readable);
        answer(value)
    })
    .await
}

/// Declines a device that knows another record than this server has.
fn continues(tenant: &Tenant, latest: &Value) -> Result<(), Failure> {
    let position = latest["position"].as_u64();
    let hash = latest["hash"].as_str().and_then(|text| text.parse().ok());
    let (Some(position), Some(hash)) = (position, hash) else {
        return Err(malformed("`latest` names no position and hash"));
    };
    if tenant.continues(position, hash)? {
        return Ok(());
    }
    Err(Failure(
        StatusCode::CONFLICT,
        "another-history",
        "the server's history is not the one the device knows".into(),
    ))
}

async fn keep(
    State(server): State<Arc<Server>>,
    Path(tenant): Path<String>,
    parts: Parts,
    bytes: Bytes,
) -> Answer {
    blocking(move || {
        let tenant = server.certified_sender(&tenant, &parts, &bytes)?;
        answer(json!({ "hash": tenant.store().keep(&bytes)?.to_string() }))
    })
    .await
}

async fn content(
    State(server): State<Arc<Server>>,
    Path((tenant, hash)): Path<(String, String)>,
    parts: Parts,
) -> Answer {
    blocking(move || {
        let tenant = server.certified_sender(&tenant, &parts, &[])?;
        let hash: Hash = hash.parse().map_err(|_| not_found())?;
        let bytes = tenant.store().content(&hash)?.ok_or_else(not_found)?;
        Ok(([(header::CONTENT_TYPE, "application/octet-stream")], bytes).into_response())
    })
    .await
}
