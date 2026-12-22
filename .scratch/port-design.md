# Event-store port: design (2026-12-21, approved by the user on 2026-12-21, all eight commits)

Step 2 of concept Section 16. Decided by the user: A) the step includes judging identity and tenancy, B) SQLite, one file per tenant, C) login with the device key, no tokens, D) design-1 stays beside the new code until the new command line covers tickets and documents.

## Crates

| Crate           | Holds                                                                                       | From design-1                       |
| --------------- | ------------------------------------------------------------------------------------------- | ----------------------------------- |
| `hone-protocol` | Canonical form, YAML profile, IDs, scopes, envelope and payload checks                      | `canonical.rs`, `yaml.rs` move here |
| `hone-store`    | The port, the SQLite log, the adapters `Local` and `Remote`                                 | Ideas of `client.rs` (reconnecting) |
| `hone-node`     | Verdicts and state of accounts, devices, layers; read rights per account                    | nothing                             |
| `hone-server`   | HTTP: login, submit, read, subscribe, content; one `Local` and one node per tenant          | Start/stop handle, SSE delivery     |

`hone-core` uses `hone-protocol` for the two moved modules and otherwise stays as it is. The old server crate is renamed `hone-server-design-1`. Deleted at the end with design-1: `log`, `replication`, `transport`, `hosted`, `client`, `process`, `contexts`, `event`, and the rest of `hone-core`.

## The port

```rust
/// The history of one tenant, as one device holds it.
pub trait EventStore: Send + Sync {
    /// Hands over events in order, all or none, with one condition for all.
    fn submit(&self, batch: &Batch) -> Result<Vec<Outcome>, StoreError>;
    /// Own events that wait for a position or were refused, in the order of submission.
    fn unsettled(&self) -> Result<Vec<(Event, Outcome)>, StoreError>;
    /// Drops a refused event from `unsettled`.
    fn dismiss(&self, event: EventId) -> Result<(), StoreError>;
    /// Records of a selection of scopes after a position, and how far the page is complete.
    fn read(&self, selection: &Selection, after: Position, limit: usize) -> Result<Page, StoreError>;
    /// Blocks until something changed since `seen`, or the time is over.
    fn wait(&self, seen: Revision, timeout: Duration) -> Result<Revision, StoreError>;
    /// Erases or moves scopes at a position, as an accepted event demands.
    fn apply(&self, effect: &Effect) -> Result<(), StoreError>;
    /// Content by hash, and storing it.
    fn content(&self, hash: &Hash) -> Result<Option<Vec<u8>>, StoreError>;
    fn keep(&self, content: &[u8]) -> Result<Hash, StoreError>;
}
```

- `Outcome`: `Waiting`, `Positioned(Position)`, or `Refused(Refusal)`: ID taken, condition failed, no right to write, too large. A refusal is not a verdict: rules reject at a position, the store refuses before one. Submitting the same event again returns its position.
- `Condition`: a list of scopes (each with or without those below) and a position; it holds while no event was added in them since. It names no event types, because a store that cannot read events could not check them.
- `Record`: position, time, hash, the scope it lies in now, and either the event or nothing (erased); and a verdict where the reader cannot judge itself (history rules 21 and 22).
- `Page`: the records and `through`, the position up to which the selection is complete, so a gap is never mistaken for a missing event.
- `Effect`: `Erase { scope, at }` or `Move { from, to, at }`. The store never interprets events; the node judges and tells it.
- Blocking, because hone's callers are; the server calls it on blocking threads. es-dcb's engine runs on a thread of its own behind the same trait.

## Adapters

**Local.** One SQLite file. Assigns the position in the same transaction as the check of ID and condition; the time is the clock, never earlier than the previous one. Several processes may write at once; `wait` notices other processes through `PRAGMA data_version`. Erasing sets the content to null with `secure_delete` and truncates the write-ahead log, because the content stays readable in it otherwise (observed).

**Remote.** The same file holds a replica and an outbox. `submit` writes the outbox and returns `Waiting`; one process at a time synchronizes. Progress is kept per scope, so a newly readable project is fetched from its beginning and judged again from there. When the server says that a scope is no longer readable, its content is erased.

**Server.** Per tenant: append, then judge in order on one thread, then deliver. Nothing is delivered beyond the judged position, so a removed member receives nothing after the removal. Login: the server sends a random challenge, the device signs it. A device that is not certified may submit only its `device.requested` and read only `tenant`. The configuration lists the SSH keys that may create a tenant.

**From one machine to a server.** The whole history is uploaded with its positions and times, only for a tenant the server does not have. The server checks order, times, and IDs and judges everything. Then the local file switches to `Remote`. Limit: a copy of the local file made earlier still believes it may assign positions; hone cannot prevent that.

## Not in this step

- Verdicts of configuration, tickets, documents, and plugins: such events stay `Undecided`. Settings that affect identity (`signatures.ssh`, `weight`) count only once configurations are judged, so the server is not for real use before the next step.
- Checkpoints: they come with that step; until then a device that joins after a deletion says that it cannot judge the earlier events.
- The new command line, MCP, GUI.

## Order of commits (each builds and passes)

1. `concept:` Section 16 gains the step "judge everything else, new command line, delete design-1" before the GUI; product concept Sections 2 and 3 say SQLite, login by device key, taking over a history.
2. `feat:` `hone-protocol`, with the suites `profile`, `canonical`, `common`, `events`, `payloads`.
3. `feat:` `hone-store` with the port and `Local`; a contract test suite any adapter runs.
4. `feat:` `hone-node`: signatures, accounts, devices; the `accounts` states.
5. `feat:` `hone-node`: layers, members, roles, moves, keys, read rights; the `layers` states.
6. `feat:` the new `hone-server`.
7. `feat:` `Remote` and taking over a history; the contract suite against a real server, and cases for offline work, lost rights, a revoked device, and a removed member.
8. `feat:` a small preview program (`hone-next`): create a tenant, add accounts and members, show the history, serve, join.

## Risks

- Whether a Rust library verifies `ssh-mldsa44-ed25519` and `sk-ssh-ed25519@openssh.com` is unchecked; tried out before commit 4. Judging needs test vectors with real signatures, which the handover had left out; they come with commit 4.
- SQLite was tried with four processes on a memory file system; the speed on a real disk is unmeasured.
