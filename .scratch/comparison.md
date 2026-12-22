# Comparison: target picture versus current concept

Compares `.scratch/vision.md` (authoritative) with `docs/protocol-concept.md`, `spec/`, and
`schemas/` as of 2026-12-13. Nothing here changes the concept yet.

Every change has an ID. Status: `open` until the user confirms or rejects it, then
`confirmed`, `rejected`, or `changed: <what>`.

Legend per area: **Stays** (current design fits the vision), **Changes** (named, needs a yes),
**Goes** (removed, needs a yes).

## A. What hone is

Stays:

- Open protocol plus reference implementation, everything open source, no commercial layer,
  no open-core boundary (concept Section 1, Question 17). Licenses and DCO (Section 14).
- Checkable without AI (Principle 7).

Changes:

- **A1** `confirmed` Section 1 says hone is "a pure artifact producer" and "not a ticket system, not
  an agent protocol". The vision makes hone a full project management system with its own
  ticket system, and puts the agent parts listed in vision.md into the protocol. Rewrite the
  goal; keep only "hone does not replace MCP or ACP for talking to an agent".
- **A2** `confirmed` Principle 4 "the server mainly replicates" becomes "the server is where
  permissions and checks are decided once for everyone" (see Section O for how that maps onto
  es-dcb, where nothing is decided by the server itself but at one place in the log).
- **A3** `confirmed` Principle 2 "artifacts are text, readable without a tool" holds only for
  documents stored in the repository. Documents stored in hone are readable through hone or an
  export.
- **A4** `confirmed` No configuration in the repository: configuration, roles, and everything
  else hone needs live in hone (user, generalizing C7, H4, B2). The repository holds only
  code and the document kinds a layer deliberately puts there (F1).

## B. Tickets

Stays:

- `external` is already a list, so one hone ticket can link to several external tickets.
- Ticket attributes, profile selection by attributes, frozen configuration per ticket
  (Principle 10, vision "changing a profile affects only new tickets").

Changes:

- **B1** `confirmed` The ticket becomes a full ticket: title, description, status, comments,
  priority, optional assignees (without one, a step waits on a role as today), due date, time,
  relations (parent, related, and more), plus custom fields with types (text, number, yes/no,
  date, user, ticket, and more). Details in B6–B8. Today the record holds only references,
  attributes, profile, configuration hash, and observed context.
- **B2** `confirmed` Tickets live only in hone (locally or on the server), not in the repository.
  A CI that needs ticket data asks hone as a user of its own with its own permissions. Keeping
  everything in the repository was a mistake (user).
- **B3** `confirmed` Every project numbers its tickets (`#42`; across projects `payments#42`).
  The number is assigned at a position of the common order, so it is unique; offline a new
  ticket shows its random ID until it is online. The random ID stays as the internal key.
- **B4** `confirmed` Connectors (Jira, GitHub, any other) sync in both directions; by default only
  comments and status go out. Which fields a connector syncs is defined by the connector.
  Connectors are product, not protocol.
- **B5** `confirmed` A running ticket may switch its profile, with permission, recorded in the
  history. Steps present in both profiles keep their state; completed steps of the old profile
  stay visible in the history but no longer count for the profile.
- **B6** `confirmed` Time: an estimate, plus recorded time as single entries (who, when, how
  long, optionally which step). The sum per ticket is computed, never stored.
- **B7** `confirmed` The ticket status is a free field with statuses configured by the layers
  (as Jira has custom statuses), independent of the steps. hone does not derive it: whoever
  wants it automated writes it (a plugin). A status that contradicts the steps is possible and
  accepted.
- **B8** `confirmed` Ticket relations use the same link mechanism as documents (forward links
  only, the reverse is computed, custom types as `x-…`), plus ready types parent, blocks, and
  duplicates. Custom fields have types: text, number, yes/no, date, user, ticket, document,
  URL, single choice, multiple choice; a field can be required. Layers define fields; a lower
  layer may add a field or make one required, never remove one from above.

## C. Layers and configuration

Stays:

- Resolution into one resolved configuration (Level 1), frozen snapshots per ticket, packages
  with `extends`, `lock.yaml` pinning, generators.

Changes:

- **C1** `confirmed` Layers form a tree of any depth (for example Acme → department Payments →
  team A); every project hangs at exactly one place in it. A personal layer applies to
  everything one person does and may only tighten too ("always a test step for me"). Today:
  packages → project → generators → ticket overrides, "deliberately no global or personal
  layer".
- **C2** `confirmed` A lower layer may add and tighten, nothing else. Adding a step, gate, or
  field, or making something required, tightens; removing loosens. Whatever an upper layer set
  cannot be changed below, not even a title, a template, or a description; whoever needs a
  variant defines a step of their own and still keeps a required step from above. Today any
  layer may remove or loosen anything (`null`).
- **C3** `confirmed` A package is a building block, not a layer: a layer adopts a package and may
  change anything in it; only what the layer then sets binds the layers below.
- **C4** `confirmed` By default every step can be skipped, with an optional reason, recorded in
  the history. A layer may forbid skipping a step or require a reason. Replaces Principle 8
  ("skipping always works, cannot be turned off").
- **C5** `confirmed` A single ticket may add steps, gates, or required fields at any time, with
  permission, recorded in the history; it never removes or loosens. Today overrides are fixed
  at the start and may loosen.
- **C6** `confirmed` Agent documents (AGENTS.md, skills, agent profiles) are layered by
  appending: a lower layer adds sections and skills of its own, never changes or removes those
  from above, and never replaces a skill from above by one of the same name. The agent gets
  everything joined top to bottom with its origin ("from Acme", "from team A"). Limit: hone
  cannot check whether an appended text contradicts one from above; only a review of the
  document or a layer that forbids changes to agent documents catches that.
- **C7** `confirmed` The whole configuration lives in hone, the project's included, with its
  plugins; every change is in the history. Nothing in `.hone/` in the repository. Today
  everything is in `.hone/` of the project.
- **C8** `confirmed` Exceptions (raised by the user; changes vision Principle 3, "not even with
  permission from above"): a person may loosen named rules, also rules of a higher layer, for
  one ticket or one step, never in a layer's configuration. The layer that set a rule decides
  who may grant an exception to it; a lower layer cannot give itself that power. A reason is
  required; the exception is in the history, the ticket is visibly marked, and the layer whose
  rule was loosened is notified. Agents never grant or use exceptions. Exception rights work
  only in an elevated mode, switched on explicitly and confirmed with the SSH key, ending after
  a short time or the one action (like `sudo`); a layer may tighten this to a separate account.

## D. Steps, profiles, and workflow

Stays:

- Step as a reusable building block, profile as a selection of steps for a kind of ticket.
- Order from inputs, outputs, and `requires`.

Changes:

- **D1** `confirmed` Workflows as configuration: a step names what follows it per outcome
  (review "accepted" → deploy, "changes requested" → back to implementation, deploy "failed"
  → fallback rollback). Parallel means several steps open at once. A later step waits for all
  of its preceding parallel steps by default; a pre-check can say otherwise. Conditions stay
  as simple as today's profile selection (a field equals a value or is in a list); anything
  more is a plugin (D2). Today a step is ready when its inputs are done; no going back, no
  fallback.
- **D2** `confirmed` Step logic as a WebAssembly plugin (for example "more than 3 modules
  touched: add an architecture review"). It is a rule over the log, so it must be
  deterministic like every check plugin: no clock, no random numbers, no network (O5).
- **D3** `confirmed` A step defines when it is done ("2 of 3 approve"). Default: every person
  assigned to the step says done; with nobody assigned, one person with the step's role.
  Today `approvals-valid` counts approvals of an artifact, and one person writes
  `step.changed`.
- **D4** `confirmed` Whether an agent may complete a step alone is set per step. Default: no,
  a human confirms; a layer or step allows it.
- **D5** `confirmed` Variants: a step holds several variants side by side (code, documents,
  diagrams); "join or own variant?"; one is chosen by the step's approval rule; parts of
  rejected variants can be taken over with their origin; rejected variants stay as project
  knowledge. A code variant is a set of recorded changes (J1); how the product keeps it on
  disk (worktree, branch) is product. Rejecting needs a reason by default, enforced by a
  standard plugin that a layer may replace (E5).
- **D6** `confirmed` Facts from the machine ("committed: yes", "branch: feat/42") are results of
  checks over the working copy (O4 b): plugins define which facts exist (for example a standard
  plugin "Git"); the protocol knows only the form fact, value, from whom, for which state.

## E. Checks and the one extension mechanism

Stays:

- WebAssembly plugins with capabilities, hash pinning in `lock.yaml`, the sandbox.
- Plugins shared as a file or link; a catalog may follow.

Changes:

- **E1** `confirmed` (extended by E5) Standard gates become standard plugins shipped with hone, switched on and off
  like any other. Today the standard gates are native code every implementation must build
  (spec/gates.md). Effect: other implementations reuse the same `.wasm`, so "the same state
  gives the same result" holds by construction.
- **E2** `confirmed` (answered by O4) `exec` gates (running `cargo test` and the like) are a second mechanism next to
  WebAssembly. The vision allows only one. Options: running a command becomes a declared,
  approved capability of a plugin; or it stays a separate gate type; or it leaves the protocol
  and becomes a product feature whose result is recorded (see O4).
- **E3** `confirmed` (answered by O4) A plugin may get more (internet, files outside the project) if declared and
  allowed by someone with the permission; layers can forbid it. Today gates may never use the
  network, only generators may. Conflicts with determinism (O4).
- **E4** `confirmed` One language plugin per language serves checks and the code graph; its
  contract is protocol, because checks rely on it.
- **E5** `confirmed` Default logic is built the way a plugin would build it, so a custom plugin can
  replace it: waiting for preceding steps (a standard pre-check), the done rule of a step
  (D3), interpreting the workflow configuration (D1), today's standard gates (E1). Replacing a
  default follows C2 like any other change. Fixed core that no plugin replaces: data formats
  and history, the order, the plugin host with hash pinning and capabilities, permissions and
  exceptions, and the layer rule "only tighten".
- **E6** `confirmed` Plugins come in packages; a package has a readable manifest file, the only
  source of a plugin's description. hone checks on install that the `.wasm` matches it and
  refuses otherwise. The entry point `describe` goes, so nothing is stated twice. A package is
  shared as one file (archive) or a link. The Extism manifest is only how hone's host loads a
  plugin at runtime, built from the approved capabilities; not part of the protocol. Content
  of the manifest: E7.
- **E7** `confirmed` The manifest holds only what cannot be derived: name with namespace
  (`acme/payments`), version, protocol version, description, authors, license, optional source
  link, dependencies with versions, and per plugin its requested capabilities in detail (hosts,
  paths, commands with arguments, environment variables, memory, time), each with a plain-text
  reason, the parameters it accepts as a schema, and for a language plugin its file extensions.
  Derived by hone and shown on install, never in the manifest: what the package adds (its
  files), entry points and the kind of plugin (exports), hashes (computed on install, stored
  on approval), the possible kinds of access (imports, compared with the requested
  capabilities; a mismatch warns). A package can suggest roles but never grants permissions
  to people.
- **E8** `confirmed` Rule plugins (O4 a) get a fixed clock (the time of their log position) and
  fixed randomness (a fixed seed) from the host, so determinism is enforced, not only
  required. Checks over the working copy get the real ones.
- **E9** `confirmed` Every decision hone makes about the process is a slot defined by the protocol
  (entry point, input, output), filled by a standard plugin that hone ships and a layer may
  replace (C2): pre-check, post-check, done rule (D3), next steps (D1, D2), variant rules
  (D5), template check (F3), field rules (B8), checks over the working copy (O4 b), facts
  (D6). The protocol defines the slots so that every implementation and every node runs the
  same plugins; hone only ships the defaults. The fixed core of E5 has no slot. Automation
  that writes events (for example setting the ticket status, B7) is not a slot but a bot user.

## F. Documents (today: artifacts)

Stays:

- Kinds defined by configuration, presets (spec, decision, test plan, module), schemas.
- Immutable once accepted and superseded by a new one: today's binding status, `supersedes`,
  computed "superseded", approvals bound to the content hash. Matches vision 6 (ADR example).
- IDs, links, anchors.

Changes:

- **F1** `confirmed` Storage is set per document kind: in hone or in the repository, never both.
  Default: in hone for every kind, the presets included; a layer may put a kind into the
  repository (for example API descriptions that move with the code). When a kind changes its
  place, hone moves its existing documents once. Today every artifact is a file.
- **F2** `confirmed` A document has no ticket field. "Created in #42" follows from the history
  (creating it is an event in #42); "used in #57, #80" follows from those tickets'
  references. hone shows both; neither is stored twice. Today a decided artifact carries
  `ticket`.
- **F3** `confirmed` Every document kind has a template with fields and sections. Loose: it only
  fills the start. Strict: the sections must exist and be filled, checked by a standard check.
  A lower layer may make a loose template strict, never the reverse (C2).
- **F4** `confirmed` Documents in hone are edited live together; offline edits merge on
  reconnect; when two people changed the same paragraph, hone shows both versions and asks.
  Documents in the repository are edited like code, within a step, landing as a file change.
- **F5** `confirmed` Sources are references with a fixed state: a document at a version, code by
  content (as in J1), a comment, an answered question, a URL copy, a ticket; web research is a
  normal document marked as agent-summarized. A URL copy (plain text, date, the passage relied
  on) is made by the machine that cites it, so hone keeps exactly what that agent or person
  saw; the server never fetches. Today links cover artifacts, code, and transcript URLs.
- **F6** `confirmed` When several tickets work on the same document or code (known from recorded
  changes, J1, and the working state of steps), the product warns; blocking is a check plugin
  like any other.
- **F7** `confirmed` "Artifact" becomes "document" and "kind" becomes "document kind" everywhere:
  concept, specification, schemas, code, GUI.
- **F8** `confirmed` The `review` block in files goes entirely: approvals and the review history
  live only in hone; the AI-drafted summary stays as a view in hone. A repository document read
  without hone shows no approvals.

## G. Process data: comments, questions, history

Stays:

- Events are never changed; a correction is a later event. Matches "nothing is lost, undo is a
  new entry, no reset".
- Comment threads with anchors, resolved and reopened.

Changes:

- **G1** `confirmed` Questions are their own thing, separate from comment threads: holder
  (person, role, or project-wide list), priority (from the ticket by default), ticket, step,
  who asked, the assumption in effect, reopening the affected part when the answer differs.
  Only a human moves a question. A comment can be turned into a question with one action,
  keeping a reference to it. Discussing a question: see G4. Today a critic's question is a
  thread of kind `question`.
- **G2** `confirmed` Automatic dropping by profile (`retention: drop`) goes. Deleting is only
  explicit: with permission and a reason, for a named scope (for example one ticket); that it
  was deleted, by whom, and why stays in the history, the content is gone (es-dcb: scope
  deletion at a position, tombstones). Archiving (not loading old data) is the product's
  business.
- **G3** `confirmed` New event types for everything decided here (ticket fields, comments,
  questions, sessions, changes and reasons, variants, documents in hone, permissions, layers,
  exceptions, time entries); today's types are recut without regard to compatibility.
- **G4** `confirmed` Comment threads can be anchored to any object (a question, a ticket, a step,
  a passage of a document, code); a thread belongs to its object. Any text can mention any
  object, like `@anna` for a person; the object shows where it is mentioned (computed, never
  stored). How a mention is typed is the product's business; the protocol stores the ID.

## H. Permissions, identity, scope

Stays:

- Roles and who has them; the server enforces the author of an event.

Changes:

- **H1** `confirmed` Permissions cover acting and seeing, as part of the protocol. Roles bundle
  rights (create a ticket, complete a step, approve, change configuration, grant an exception,
  see, ...). A layer grants roles to people or groups for everything below it; a lower layer
  may only restrict (C2). Seeing works through scopes (O7). Default without rules: everyone
  involved has every right except granting exceptions, which always needs someone named for
  it (C8). Revoking seeing stops new content only; the product deletes what a client holds
  once it loses the right to see it (a courtesy of a cooperating client, not a guarantee: a
  modified client or a copy keeps it). Today: roles with `can: [act, comment, approve]`;
  seeing not normative; Question 50 open.
- **H2** `confirmed` (through H1 and O7) Visibility below the project: a ticket with its sessions and documents visible
  only to a team. Today "there is no scope below the project; a confidential ticket gets its
  own project" (Question 20).
- **H3** `confirmed` Login with SSH keys: a person registers their public SSH key in hone; every
  device has its own device key, confirmed by the SSH key on first login (the node key of
  es-dcb, O11). Company login (SSO) later as an extension. Today: bearer tokens, OAuth 2.0
  and OpenID Connect planned.
- **H4** `confirmed` Roles and actors leave the repository file (`actors.yaml`) and are managed in hone
  (they are permissions). Today handles in the repository, generators from CODEOWNERS.
- **H5** `confirmed` Workspace, project, ticket become: layers (any depth) → project → ticket. The
  workspace is the top layer. Tenant separation stays: nothing crosses tenants.
- **H6** `confirmed` Principle 5 "nothing is shared across projects" now has an exception:
  configuration and agent documents flow down from layers above the project. Data (tickets,
  documents, events) still belongs to exactly one project.

## I. Agents

Stays:

- Agents run on the user's machine; hone talks to them over MCP and ACP (product).
- An agent writes only through the same commands and gates as a person.

Changes:

- **I1** `confirmed` Shared session context belongs to the ticket; anyone allowed on the ticket
  continues it with their own agent. Default: everything is shared, the full conversation
  included; a layer may forbid storing the full conversation (then only decisions, open
  questions, touched files, and sources stay). Before sharing, the user may remove single
  messages; that something was removed is in the history. Today transcripts are only linked,
  never stored (Question 18), and chats are local to one GUI.
- **I2** `confirmed` Every event names the human and, where an agent acted, the agent (product
  and, if known, model): "Claude Code for Ben". An agent may at most do what its human may,
  further limited by the agent rules (D4, C8). The device confirms with the human's key that
  the agent works for them. Today the agent writes under an author of its own, never the
  person's.
- **I3** `confirmed` (through M1) The agent parts listed in vision.md (session context, actor on behalf, questions,
  reasons, agent document layers, per-step agent rule) move into the protocol. Today agents
  are entirely tool.

## J. Reasons behind code

Stays:

- Mapping commits to tickets is the product's job (concept Section 12, "Ticket ↔ code").

Changes:

- **J1** `confirmed` (from the vision, settled in this session) New protocol entity: a change (files, text before and after, who, when, which
  step), anchored by content, with references (session, step, sources) and an optional written
  reason. Several reasons per line stay visible, optionally marked "replaces" or "adds to".
  Today there is only the thread anchor `change` (a reference to an external change).
- **J2** `confirmed` The protocol defines only the change event. How changes are captured (agent
  hook, IDE extension, file watcher, diff at the end of a step) is product. Without an agent,
  a change is a human change; captured only as a diff, it has no finer steps.

## K. Code graph, architecture, infrastructure

Stays:

- Modules as named boundaries with anchors (preset `module`); `context.observed` for which code
  a ticket touches.

Changes:

- **K1** `confirmed` Code graph, measurements over time, infrastructure extracted from Compose,
  Terraform, Kubernetes, and the cartogram view are product. Architecture rules ("module A
  must not use B") are checks over the working copy (O4 b), fed by the language plugins (E4).
- **K2** `confirmed` A node measures (CI, or the machine completing a step) and stores the result
  in hone. When and in which format is the product's business; the protocol allows product
  event types (`x-…`) that it does not check. Changes Question 13 for measurements.

## L. Server, storage, offline

Stays:

- Works alone without a server; a server (Docker) for teams; real time.

Changes:

- **L1** `confirmed` Completing a step offline is prepared and shown as "completed, awaiting
  confirmation"; it counts once it has its position in the common order and the rule accepts
  it there; if the rule rejects it, it is undone visibly with the reason (O2). Today everything
  works offline and the server checks only identity and approval roles.
- **L2** `confirmed` The shared folder and the Git branch go entirely, also as a backup target
  and as a fallback; they are not considered in any further design. A single user backs up
  through an export or the backup of their machine.
- **L3** `confirmed` Contexts (server and identity per tenant, stored locally) stay product; they
  hold the SSH key reference and the device key instead of a token (H3).

## M. Protocol versus product

Changes:

- **M1** `confirmed` Protocol: data formats, the server interface, checks and step logic (plugin
  contract), the agent parts of I3. Product: CLI, GUI, extractors, connectors, agents, MCP.
  Today the protocol also holds the event log per device and the replication contract in a
  specific form (see O).
- **M2** `confirmed` The conformance levels (Core, Flow, Extended) are rebuilt around the new areas.
- **M3** `confirmed` `CLAUDE.md` "Protocol versus tool" and the specification chapters follow once the
  above is confirmed.

## N. GUI (product)

Stays:

- Ticket-centred layout: context left, editor middle, agent and history right (GUI v2).
- Keyboard first, calm.

Changes:

- **N1** `confirmed` Scratchpad reachable from everywhere, private until shared, with several
  independent pages to sketch, discard, or convert into a ticket or document with one action.
- **N2** `confirmed` Agent questions one at a time with everything needed to answer them; the agent
  suggests where to move a question, the human confirms.

## O. Event sourcing and sync

### O.1 Today

- One append-only log per device and project; order by causality (`after`, `seq`), then ID;
  merging is a set union, so there are no merge conflicts and no global order.
- The server only replicates, checks the author and the role of approvals, never rewrites.
- Peers: server (HTTP, NDJSON, Server-Sent Events), shared folder, Git branch.
- No encryption; identity by bearer token; no permissions below "member of the project".

### O.2 es-dcb and anagraph, in short

- **es-dcb-sync:** one totally ordered log per tenant; a central sequencer assigns positions and
  signs, but reads no payload and runs no domain code. Envelopes are end-to-end encrypted
  (MLS groups per scope prefix; prefixes of groups never overlap). Scopes are hierarchical
  names (`project/x/ticket/y`). Rights per prefix in Ed25519 certificates signed by the
  tenant's authority: `READ` (hold the keys, see), `WRITE`, `MANAGE`, `SNAPSHOT`. Domain rules
  are deterministic, one per event type, run by the sender optimistically and by every
  receiver at position P against the log up to P−1, reading only within the envelope's scope
  and below. Rules change only through the log. Own events come back to be confirmed or
  compensated. Retention deletes a scope at a position; purge comes later.
- **anagraph (reference model, DCB):** events with tags instead of streams, queries as
  OR-of-AND over tags, append with a condition ("nothing matching this query since position
  P"), SQLite and PostgreSQL backends.

### O.3 Mapping the vision

- **O1** `confirmed` A single global order replaces per-device logs; `device`, `seq`, `after`,
  `fork`, and the cursor per device go. hone's protocol defines events, rules, rights, slots,
  and the properties it needs from below (one order per tenant, rules judged at a position,
  scopes with rights). For the wire between nodes and server it refers to es-dcb's wire format
  once that is stable; until then the wire of the interim server (O17) belongs to the
  reference implementation and is not normative.
- **O2** `confirmed` (through L1) "Completing a step needs the server, decided in one place" becomes "decided at one
  position in the log": the completion is valid when the rule accepts it at its position, and
  every node computes the same verdict. Offline, a completion can be prepared; it counts only
  once it has a position, and is undone visibly if the rule rejects it there. Same effect for
  the user as vision 9.
- **O3** `confirmed` Content-reading services (connectors, search, notifications, bots): in the
  default trusted-server mode (O13) they run with the server in the same Docker setup
  (technically nodes with keys, nothing to set up); in end-to-end mode they are nodes the
  tenant runs and deliberately grants read rights.
- **O4** `confirmed` Two kinds of checks. (a) Rules over the log (who may complete a step, "2 of 3
  approved", permissions, step logic) must be deterministic, because every node runs them at
  the same position; they are WebAssembly plugins whose hash is in the log, which also answers
  es-dcb's open question about distributing rules. (b) Checks over the working copy (tests,
  compiling, language plugins reading source files, network) cannot be rerun by every node:
  one node runs them and records the result as an event, and a rule of kind (a) decides
  whether that result counts (default: every result counts; tightenable, for example "only
  results from CI"). Running a command and network access are declared, approved capabilities
  of kind (b) only, so `exec` gates are no second mechanism (answers E2, E3).
- **O5** `confirmed` (through D2) Step logic (D2) is a rule of kind (a), so it must be deterministic as well. Today's
  rule "a plugin must not use clock or random numbers" extends to it. (Open question from the
  handover; leaning: yes.)
- **O6** `confirmed` Layers onto prefixes: checked, they do not map directly. Reasons: a person layer
  is not an ancestor of a project; moving a project to another team would change its scope,
  and a scope is fixed per event; a rule reads only within its scope and below, so it cannot
  read the department's settings above it. Proposal: layers are configuration events in a
  scope of their own; the resolved effect is written into the project's or ticket's scope as
  a snapshot event (today's frozen snapshot), which the rules then read. A change above
  reaches running tickets only by an explicit switch, as today.
- **O7** `confirmed` Seeing maps onto `READ` and encryption groups. Visibility is decided per
  scope: a restricted ticket lives in a scope in a group of its own, for example
  `project/x/restricted/ticket/y` next to `project/x/open/...`, because group prefixes may not
  overlap. Restricting a ticket later moves it: hone copies it into a restricted scope and
  deletes it at the old place, and shows who could see it until then; they keep what they
  already received, but see nothing new. Fine-grained "may do" lives in hone's rules; es-dcb
  enforces only the coarse `WRITE` per prefix.
- **O8** `confirmed` (through B3) Ticket numbers (B3) are possible: a rule assigns the next number at a position,
  so it is unique; offline a ticket has its random ID until it gets its number.
- **O9** `confirmed` (through F4) Live co-editing of documents (F4) rides on the same log: edits are events, the
  order is global, merging is deterministic; "both changed the same sentence" is a rule that
  keeps both and asks.
- **O10** `confirmed` A single user runs the same engine with the order assigned locally on their
  machine; when a server comes, the whole history moves to it. Request to es-dcb, for es-dcb
  to consider: support moving a log from a local sequencer to a server.
- **O11** `confirmed` (through H3) Identity: SSH login (H3) and es-dcb's Ed25519 node keys fit together: the user's
  SSH key authenticates to the server; each device holds a node key with a certificate signed
  by the tenant's authority. Who holds the authority key (for a single user: they do; for a
  team: an administrator, never the sequencer) is a product decision.
- **O12** `confirmed` (through G2) Retention and "nothing is lost" (G2): es-dcb deletes scopes at a position and
  purges later. Forgetting for data protection stays possible as a recorded deletion.

- **O13** `confirmed` es-dcb must offer a trusted-server mode as hone's default: the server holds
  the group keys and is the recovery node, so new devices, lost devices, search, notifications,
  connectors, bots, and CI work without extra nodes. End-to-end encryption, where the server
  reads nothing, is a tightening a tenant switches on. es-dcb lists this as an open question
  ("secondary deployment profile"). A request to es-dcb; es-dcb is not changed here.
- **O14** `confirmed` es-dcb must let a rule read declared scopes beyond its own subtree, valid
  only if every node that may read the rule's scope may also read those scopes (checked
  through the certificates, so still deterministic). Without it, a rule in a ticket cannot read
  the project's documents ("implementation needs an accepted decision") or sibling tickets.
  Copying facts into each ticket instead would create a second source of truth. A request to
  es-dcb; es-dcb is not changed here.
- **O15** `confirmed` Accepted drawback: collaboration needs a server (the shared folder and the
  Git branch are gone, L2). Acceptable only if the Docker server is easy
  to set up.
- **O16** `confirmed` Accepted drawback: es-dcb is unfinished and far more complex (MLS,
  certificates, authority key, rewind after a server restore); hone's own log and replication
  specification and code go. The narrow interface keeps hone from waiting. Who holds the
  authority key stays invisible to a single user (product).

- **O17** `confirmed` hone reaches event store and sync through a port shaped after es-dcb, not
  after today's sync: scopes, one order, append with a condition (as in anagraph), own events
  confirmed or rejected, read and subscribe from a position. Today's code is adapted to the
  port where it does not fit. Two adapters until es-dcb is ready: the local log of a single
  user, and today's server extended to assign a position to every event (a simple sequencer
  without encryption, the trusted-server default of O13). es-dcb becomes the third adapter.
  Built after this comparison and the concept change.
- **O18** `confirmed` Request to es-dcb, for es-dcb to consider: when a node loses `READ` on a
  scope, its engine deletes the payloads and keys of that scope it holds, so every conforming
  engine enforces it instead of each product. It cannot be a guarantee (a modified engine or
  a copy keeps the data); it makes deletion the rule for honest nodes.

## P. Raised during the rewrite of the concept

- **P1** `confirmed` Signatures (raised by the user, 2026-12-15): every change must be traceable to
  the person's SSH key, as a signed Git commit is. A person registers one or more SSH public
  keys (one key on several devices, or one per device). The SSH key confirms each device's key
  once (H3); the device signs every event, so every node can check event → device → SSH key.
  Events of weight (granting or using an exception, approving, completing a step, changing
  rights, roles, members, or a layer's configuration, deleting, registering or revoking keys)
  carry a fresh signature with the SSH key itself; a layer may extend that list. The elevated
  mode of C8 is "the SSH key is unlocked". Signing every event with the SSH key directly was
  rejected: live editing writes many events, and hardware keys that need a touch per signature
  would be unusable.
- **P2** `confirmed` References across projects (raised by the user, 2026-12-15; example: a
  feature needs ticket `app#17` and ticket `webshop#42`). Any object may refer to any object of
  another project of the same tenant, never across tenants. Whoever may not see the target sees
  only its key (`app#17`), no title; the reverse reference is computed and shown only to those
  who may see the source. Such references are shown, never checked: no rule reads another
  project. Open for later: cross-project checks as results recorded by a node that may read
  both, allowed by the target's side, counted by a rule (like O4 b). `parent` may point into
  another project, so a feature ticket in one project has its parts in others.

- **P3** `confirmed` Confidential work (raised by the user, 2026-12-15; replaces the restricted
  scope of H2 and O7 and narrows P2): there is no visibility below a project. Work only some may
  see is a project of its own, any number of them. A project may name one other project whose
  scope its rules read, read-only and not transitive, so a security project's checks see the
  decisions and modules of the project it fixes; every member of the naming project needs
  `project.read` on the named one. Tickets move between projects with `ticket.move` (and
  `ticket.create` on the target), as copy and delete: same ID and snapshot, new number, the old
  number never given again; documents stay. `ticket.restrict` goes. Reason: one mechanism for
  seeing, no counter that some nodes cannot count, confidential documents land in the
  confidential project, while checks against the fixed project still work.

## Q. Rules settled while rewriting (2026-12-15)

- **Q1** Any layer may define groups of people; they apply below it.
- **Q2** Membership belongs to a layer and covers everything below it; a member of the top
  layer sees everything until rules restrict it.
- **Q3** Whoever creates the tenant holds every right on the top layer, naming who may grant
  exceptions included.
- **Q4** A personal layer applies to the tickets the person starts, is frozen with them, and is
  visible in the ticket as a layer of its own.
- **Q5** Rights are a fixed list checked by the core, plus custom rights `x-…` that only rule
  plugins evaluate.
- **Q6** The protocol version is an event in the tenant's log; events after it are judged by it.
- **Q7** Every position has a time assigned by the sequencer that never goes back; rule plugins
  get it as their clock (request to es-dcb if it lacks one).
- **Q8** A rejected event keeps its position and is rejected on every node; later events are
  judged each at their own position; resubmitting is a person's decision.
- **Q9** A lower layer may take rights away from a role defined above, never add any; it
  assigns roles to its own members for its subtree (`layer.manage-members`). Only the layer
  whose rule it concerns names who holds `exception.grant`.
- **Q10** Terms: an account is a person or a bot; a member is an account of a layer; "user" is
  not a term of the concept. Rights are named `<object>.<action>` after the objects of the
  concept (fixed list in Section 4), so a tenant can be as fine-grained as it wants; roles bundle.
- **Q11** A layer may name steps required for every ticket of its subtree; every profile
  contains them. Lower layers add profiles and selection rules; rules from above are tried
  first.
- **Q12** Values from above are fixed except in the direction the protocol names (table in
  Section 6); a plugin's manifest may name a direction for a parameter.
- **Q13** A project is the lowest layer of its branch and the only layer that owns data.
- **Q14** New right `ticket.update-configuration` for switching a running ticket to the
  current configuration.
- **Q15** One package format for configuration and plugins.
- **Q16** The concept is split: `docs/protocol-concept.md` (protocol only) and
  `docs/product-concept.md` (product, short for now). Replaces the earlier answer "short product
  chapter inside the concept".
- **Q17** Two packages: `hone/core` (the standard plugins of every slot, adopted by the top
  layer when a tenant is created) and `hone/standard` (presets, nothing required, offered by
  the product, optional).
- **Q18** Priority is an ordered list configured by layers; lower layers may add values.
- **Q19** A ticket status has a rank (integer, may repeat) for sorting only; no "finished"
  category: the protocol never needs it, filters are product, plugins take finished statuses as
  a parameter.
- **Q20** A ticket has `responsible` accounts; who works is set on the step. A step without
  assignees waits on its roles.
- **Q21** A required field says from when it applies: at creation (default) or before a named
  step completes; lower layers may only move it earlier.
- **Q22** The normal order follows from inputs, outputs, and `requires`; outcomes with `next`
  only for deviations (back, fallback, branch).
- **Q23** Completing a step locks nothing. A later change of an approved document shows the
  step as "changed since completion" (computed); a layer may tighten so the step counts as done
  only while its approvals match.
- **Q24** A result of a check over the working copy names a working-copy hash defined by the
  protocol (sorted paths and file hashes; which files count is the product's); no node reruns
  it, a rule decides whose results count.
- **Q25** Rule plugins are limited by fuel (counted instructions) set in the manifest, not by
  time; exceeding it is the same failure on every node. Working-copy checks keep a time limit.
- **Q26** Rule plugins read the history themselves through a read-only, deterministic query host
  function (events up to P−1 in the allowed scopes); the protocol defines the query and the
  event types, not per-slot projections.
- **Q27** Commands of working-copy checks are declared in the manifest with fixed arguments; the
  host runs them and hands the output to the plugin.
- **Q28** Every object's ID is a UUIDv7, never shown to people. Tickets, questions, and
  documents get numbers, each counted on its own: tickets and questions per project, documents
  per project and kind (`#42`, `Q 7`, `ADR 12`). Assigned by a rule at the position.
- **Q29** A document in the repository holds only its ID (front matter) and its content; status,
  links, approvals, and number are in hone. Same content hash rule wherever a document is
  stored; live edits conflict when the replaced passage changed since the edit's base.
- **Q30** An answer marked "differs from the assumption" makes the question's step count as open
  again (computed) until it is completed again.
- **Q31** A session stays on the device until handed over, ended, or shared (at the latest when
  the step completes); removed messages leave only a note.
- **Q32** A reason can be added later, marked as such; checks requiring a reason apply at the
  moment of the change.
- **Q33** Conformance levels: Reader, Node, Full.
- **Q34** "Done" is a statement per account that names the step's round; the done rule computes
  whether the step is done. A statement for a round already closed at its position is
  rejected; work written meanwhile stays.

- **Q35** Creating a numbered object writes a record of its ID and kind into the project's
  scope; the number follows from the records before it, so every node counts the same and
  deleted or moved objects' numbers are never reused.
- **Q36** The content hash covers a document's fields (with `title`), the links that carry its
  statement (`supersedes`, `affects`, `verifies`), and its body. Navigation links (`relates`,
  `depends-on`, `code`, ticket relations, `x-…`) stay outside and may change even on a binding
  document. Standard plugins rely only on links inside the hash. Reason: extending a decision's
  reach is itself a decision, while navigation grows with the project and breaks on refactoring.
- **Q37** Every document has a required `title`, part of the content hash.
- **Q38** IDs are written as lowercase UUIDv7 text without a type prefix; the type follows from
  the field or the event type.
- **Q39** SSH algorithms of version 1: `ssh-mldsa44-ed25519` (recommended), `ssh-ed25519`,
  `sk-ssh-ed25519@openssh.com`, `ecdsa-sha2-nistp384`, `rsa-sha2-512` with at least 3072 bits;
  no P-256, not even `sk-ecdsa`. Every signature names its algorithm; the allowed list is a value
  of the top layer, tightened by removing algorithms. Reason (researched 2026-12-15): P-256 is
  rumoured weak and distrusted by Chrome, Mozilla, Apple, and Edge from 2027-03-15; OpenSSH 10.6
  enables the hybrid post-quantum `ssh-mldsa44-ed25519`, and SSHSIG works with it (checked
  locally with `ssh-keygen -Y sign`).
- **Q40** Device keys are Ed25519 like es-dcb's node keys, with the algorithm named so it can be
  replaced. Request to es-dcb (recorded, not made): algorithm agility and hybrid signatures.
  Accepted limit: a break of Ed25519 makes device signatures forgeable until the switch; events
  of weight still carry the SSH signature.
- **Q41** Certificates of devices do not expire; revocation is an event, and events of a revoked
  device positioned after the revocation are rejected.
- **Q42** New rights `account.create` and `account.manage` (others' keys, devices,
  deactivation), on the top layer; an account manages its own keys and devices.
- **Q43** The role `member` ships in `hone/core` with every right except `exception.grant` and is
  held by every member. The top layer adopting `hone/core` may change or replace it; lower layers
  only take rights away. Without `member`, members hold only the roles assigned to them.
- **Q44** An exception loosens only values of the ticket's configuration (its snapshot): for
  example fewer approvals, skipping a step whose skipping is forbidden, a check, a required
  field, `agent-completes`. It never grants a right; rights come only from roles. Model:
  `exception.granted` (ticket, optional step, the loosened value, who may use it, reason) and
  `exception.used`, from whose position the value applies to that ticket.
- **Q45** Rights are never frozen: members, groups, roles, and assignments count as they are at
  the event's position, so taking a role away reaches running tickets at once. The snapshot
  holds only the process configuration. The core reads the scopes of the layers on a project's
  path; every member of a layer may read the scopes of the layers above it; `layer.read` now
  means reading layers off one's own path.
- **Q46** A node that joins after a deletion starts from a checkpoint (state and verdicts at a
  position) provided by a node with the new right `checkpoint.provide`, checked against the
  store's hashes of deleted records; it judges everything after it itself. It trusts the
  provider for the time before the deletion. Same model as es-dcb's snapshots, named checkpoint
  because snapshot already means a ticket's frozen configuration.
- **Q47** Documents and questions get scopes of their own (`project/<p>/document/<d>`,
  `project/<p>/question/<q>`), so each can be deleted on its own and subscribed to alone; their
  number records stay in the project's scope.
- **Q48** A layer's configuration change writes its whole configuration (`layer.configured`); a
  layer removes its own definition by leaving it out. Settings (`weight`, `reads`,
  `signatures.ssh`) count at the event's position like rights and are not frozen; the rest is the
  process configuration, resolved and frozen. Tightening directions are marked in the schemas in
  the vocabulary a manifest uses for parameters, so one check covers every value. Inside a
  definition from above a lower layer may add entries only to maps marked for adding (checks of a
  step); outcomes never.
- **Q49** A package's content counts as if set by the adopting layer, which may change it freely
  and leave parts out (`omit`); only the result binds below. Events name packages by hash; nodes
  fetch the files by hash (new need from the store; request to es-dcb recorded). Packages only
  suggest roles: when a tenant is created, `layer.configured` adopting `hone/core` and
  `role.defined member` follow `tenant.created`.
- **Q50** The snapshot is an event of its own (`ticket.configured`), checked by every node against
  the resolution at its position; a mismatch rejects only the snapshot, the ticket exists without
  configuration (`configuration-missing` for statements that need rules) until a new snapshot
  counts. The same event switches a running ticket. Reason: offline work is not lost, like a
  closed round. Additions apply again after a switch; exceptions lapse visibly (product idea: a
  view to work through exceptions).
- **Q51** Origins keep the looser values above a tightened value; an exception needs a grant from
  every layer whose value is stricter than the new value.
- **Q52** A generator writes ordinary events of a layer (configuration, groups, roles), signed by
  an account with the rights for them; nothing records that a generator produced them.

- **Q53** Ticket events (2026-12-15): `ticket.updated` sets fields in one map (standard names
  reserved) and clears them through an explicit list `clear`, not `null`; lists are replaced whole.
  The description is edited live with the edit events of documents.
- **Q54** Drafts: a ticket, a document, and an agent's question begin as a draft, visible in the
  project, without a number, not judged by its configuration; submitting writes the numbered
  record and checks required fields (`required.submitted`, `required.before` steps). Creating
  directly is drafting and submitting at once. Drafts only the author sees are product (device).
  Reason: feedback before required fields, no numbers for abandoned ideas, nothing lost offline.
- **Q55** Status and priority are optional until set; a layer may make them required. No
  prefilled value in the protocol.
- **Q56** Statuses, priorities, and choice values are maps keyed by a name (the stable key that
  tickets store) with a `title` (what people see) and, for statuses and priorities, a `rank`;
  lower layers add entries. A name is access, the title display; neither is a category.
- **Q57** Custom field types: choice values may be added below; account, ticket, document, and
  URL fields have a fixed flag `multiple`; numbers are integers.
- **Q58** Moving a ticket: two events, `ticket.moved` in the old project and `ticket.arrived` in
  the target (the numbered record for the ticket and its questions). The store moves the
  ticket's events unchanged with their verdicts once both count (new need from the store,
  request to es-dcb); target nodes that cannot read the old project take the verdicts as from a
  checkpoint; where the target reads the old project, its nodes check the arrival
  (`move-missing`). A half that counts alone stays visibly incomplete.
- **Q59** Links: generic `link.added` / `link.removed` in the source's scope for navigation links
  of any object; statement links of documents stay document content. A link stores only the
  target's ID, so it survives moving; non-readers see only that a linked object exists.
- **Q60** Time entries: `time.recorded` (entry, account, date, minutes, optional step) and
  `time.removed`, both `time.record`; never judged by the configuration.
- **Q61** Observed context: `context.observed` (a module document or an anchor, optional source
  by ID), `context.confirmed` (a person only), `context.removed`.
- **Q62** Object state is normative from the tickets chapter on (`schemas/state/`,
  `schemas/tests/state/`); accounts and layers follow in a step of their own.
- **Q63** `reads` names several projects (not transitive, read-only, every member needs
  `project.read` on each). Reason: a security project fixes code of several projects.
- **Q64** Sharing a single object with accounts outside its project (an outside expert, drafts
  for invited accounts only) is an open question of the concept, not decided.
- **Q65** Workflow (2026-12-17): a slot that decides more than acceptance returns a result as part of
  the verdict; the done rule decides at each statement whether it completes the step and with which
  outcome. Reason: two statements written offline complete a "2 of 3" step without a further event;
  a reader takes the result as given, like the verdict.
- **Q66** A step starts explicitly (`step.started`), which opens a round; `next` and `before-start`
  judge the start. Reason: conditions met later (a fact, a blocking ticket closed) can still let a
  step start; the step is the frame "start ... end".
- **Q67** A required step holds up the steps after it until done or skipped; an optional one holds
  up nothing. Skipping stays a normal action with `step.skip`; only where a layer forbids it does
  it need an exception.
- **Q68** Selection rules are a list (`add`, above first); a rule without conditions matches every
  ticket and serves as a layer's default; no rule matching means no profile, only required steps.
  The rules are data of the standard plugin of `select`, which a layer may replace.
- **Q69** The profile is named by `ticket.submitted` and checked by `select`; later field changes do
  not change it; switching is `ticket.profile-switched` with `ticket.switch-profile`. Drafts have no
  profile and no steps.
- **Q70** Step definition: `title`, `works`, `inputs`, `outputs`, `requires`, `outcomes` fixed;
  labelled checks added below; `done` holds the done rule's parameters; `skip.allowed`,
  `skip.reason`, `reject.reason`, `agent-completes` tighten. `works` is not narrowed below (with
  `subset` nobody might be left to work).
- **Q71** Profiles: `{ title, steps: { <step>: { required } } }`; lower layers add steps to a
  profile from above and make them required.
- **Q72** Assignment per ticket (`step.assigned`, `step.unassigned`, `ticket.edit`); an assigned
  account still needs one of the step's roles, checked at its statement; an account with one of
  the roles and `step.complete` may assign itself and remove itself.
- **Q73** Variants: a choice is needed only with two or more variants not rejected; choosing one
  rejects every other, with one reason and optional reasons per variant.
- **Q74** Plugins (2026-12-17): a layer names a plugin as `<package>/<plugin>`; the name resolves to
  the package adopted by the setting layer or the nearest layer above it, so a lower layer adopting
  another version changes nothing set above. The resolved form is `{ plugin, package: <hash>,
  params }`; fuel, memory, and the parameter schema stay only in the manifest (single source). A
  snapshot needs no package configuration, but the package's files by hash.
- **Q75** A package is a file tree: `manifest.yaml`, optional `config.yaml` (an addition),
  `plugins/<name>.wasm`; no symbolic links. The archive is the product's business. The package hash
  is the tree hash, the same definition as the working-copy hash, so the same content in another
  archive keeps its hash.
- **Q76** Tree hash: one line per file `<hex sha256>  <path>\n` (the format of `sha256sum`), sorted
  by the UTF-8 bytes of the path; the hash is `sha256:` and the SHA-256 of that text. The executable
  bit is ignored; a symbolic link in a working copy counts as a file whose content is its target.
- **Q77** Manifest dependencies bind: adopting a package needs each dependency adopted by the same
  layer or one above in a compatible version (same major, at least the named one; for 0.x the same
  minor), otherwise `dependency-missing`.
- **Q78** `package.approved` in a layer's scope names only the package hash, which covers manifest
  and `.wasm`; it counts for the layer and below. Only packages with plugins need an approval
  (`package-unapproved`); a configuration-only package runs no code. No revocation: a layer stops
  adopting the package.
- **Q79** Capability limits (`capabilities`) are a setting: they count at the position and judge
  approval, adoption, and `check.recorded`, so a result of a plugin forbidden later no longer counts.
  Lists (`hosts`, `paths`, `commands`, `env`) tighten by `subset`, limits (`memory`, `fuel`, `time`)
  by `lower`.
- **Q80** The query returns only accepted events (with position and result), up to P−1; a scope
  matches exactly, or with all scopes below it when asked. A scope a rule may not read returns an
  error value to the plugin.
- **Q81** A finding is `{ code, message, object? }`, without levels: every finding rejects, every
  finding of a check fails it. A rejected verdict carries all findings; its code is the first one's.
- **Q82** Checks: an entry of a step's `checks` names a rule plugin (judges itself) or a check
  plugin. For a check plugin, the rule slot `before-complete` (and `before-start`) decides whether a
  recorded result counts: same plugin and parameters, the working-copy hash of the statement, no
  findings; its standard plugin's parameter `by` narrows who records. `step.started` and
  `step.stated` name an optional working-copy hash. Facts are an optional output of a check, not a
  mechanism of their own; requiring a fact is a parameter of the fact plugin. Language plugins are
  named in `languages` (`add`); two plugins for one extension conflict. The concept's check slots
  `working-copy` and `facts` become the entry point `check`.
- **Q83** `check.recorded` is written in the project's scope, so one run serves every ticket of the
  project.
- **Q84** Generators get a minimal contract: entry point `generate`, input parameters and the
  layer's configuration, output drafts of events (`type`, `scope`, `payload`) that an account signs.
- **Q85** Fuel counts one unit per executed instruction of the plugin's module, with the zero-cost
  instructions of wasmtime's default model listed in the specification; host functions cost
  nothing. Rules must state `fuel` and `memory` in the manifest; there is no default. Risk noted:
  Extism runs its kernel as WebAssembly in the same store.
- **Q86** The binding between host and `.wasm` is Extism's plug-in ABI (module `extism:host/env`),
  cited normatively: PDKs exist in many languages and hone's language plugins already use it. Another
  implementation provides the kernel's functions as host functions; fuel counts only in the plugin's
  module. Build-time rules with it: NaN results are canonicalized; threads and relaxed SIMD make a
  package invalid; language plugins lose the `state` input of design-1 (a second state for comparing
  belongs to the changes chapter).
- **Q87** (2026-12-18) The standard plugins chapter covers now the plugins of the written chapters;
  each later chapter adds its standard plugins there (template, approvals, threads, anchors, API).
- **Q88** `next` alone judges the order (settled, preceding required steps, outcome targets);
  the standard plugins of `before-start` and `before-complete` judge only recorded check results and
  accept anything else. Workflow rule 22 and the concept's slot table changed.
- **Q89** One plugin `hone/core/recorded` fills both check slots; slot plugins otherwise carry the
  slot's name (`select`, `next`, `done`, `variants`, `fields`).
- **Q90** Parameters: `recorded.by` (accounts, `subset`, absent = anyone with `check.record`);
  `done.min` (integer >= 1, default 1, `higher`: without assignment the min-th distinct `done`
  completes, with assignment every assigned and at least min); the others have none.
- **Q91** Git is not in `hone/core`: a package of its own (`hone/git`), not normative.
- **Q92** `hone/core/unblocked` (rule for a step's checks), parameter `statuses` (`add`): a ticket
  that blocks no longer blocks once its status is one of them; code `blocked`.
- **Q93** Test cases `schemas/tests/rules/<plugin>/<case>.json` (history as state cases, the rule
  input, expected verdict with result or the codes of all findings in order); the manifest of
  `hone/core` lives at `schemas/packages/hone/core/manifest.yaml` with provisional fuel and memory.
- **Q94** The done rule's parameters: the slot `done`'s params are the floor, each step's `done` is
  merged over them under the plugin's directions while resolving; the snapshot holds the merged
  step `done` with defaults written out, which the rule gets. `unblocked.statuses` tightens by
  `subset` (correcting `add` from Q92).

## Result

Every change is confirmed (2026-12-14). Requests to es-dcb, not changed here: O13
(trusted-server mode as default), O14 (rules may read declared scopes), O18 (engines delete
data of a scope whose `READ` is lost), O10 (moving a log from a local sequencer to a server).
Accepted drawbacks: O15, O16. Raised by the user beyond the vision: A4, C8, E5, E9, G4.

Next phase: rewrite `docs/protocol-concept.md`, then `spec/`, `schemas/`, and `CLAUDE.md`
(M3); then build the port of O17.

## Open (raised 2026-12-16)

- `layer.moved` is written in the moved layer's scope but needs a right on the new parent, whose
  scope nodes of the moved layer may not read (history rule 16). Options: two events as with
  moving a ticket, or one event in the scope of the lowest common layer. Ask at the end of the
  rewrite.

## Documents chapter (2026-12-18)

- **D1** Document events are judged by the project's resolution at the position, no personal layer, not frozen.
- **D2** `document.drafted` optionally names `ticket` and `variant`; "used in" is computed.
- **D3** The kind is named only in the draft; the counter reads the draft.
- **D4** Content: fields (`title`, `anchors`, own), statement links (`supersedes`, `affects`, `verifies`), body. Navigation links `depends-on` and `code`.
- **D5** `text.edited` with `base`, `from`/`to` in code points; conflicting edits rejected (`edit-conflict`), later edits of the same device on a rejected edit too.
- **D6** Binding status needs `document.approve`; bound from the first binding status on.
- **D7** Slot `template` judges submission and status changes; sections with `rank` and `required`.
- **D8** Repository storage: file format, `path`, `documents.moved`; content learning in changes.
- **D9** Labels unique per configuration (`label-taken`).
- **D10** Living kinds may have non-binding statuses.

## Discussion chapter (2026-12-18)

- **E1** Approvals are counted by the check `hone/core/approvals`, not the done rule (concept §11 corrected).
- **E2** Documents of a step: kinds of `inputs`/`outputs`, drafted in the ticket or linked from it, not of a rejected variant.
- **E3** An approval of a hash that is not the current content hash is rejected (`hash-mismatch`).
- **E4** `veto` parameter (default false): a standing request for changes holds the step up.
- **E5** Parameters `min`, `role` (held at the judged event's position), `others` (four eyes), `veto`.
- **E6** A variant is approved by choosing it; code approvals come with changes (concept adjusted).
- **E7** `current` in the done rule's parameters, read by `next`: a step changed since completion is not settled.
- **E8** Thread events in the object's scope; texts immutable; code/change/session anchors in later chapters.
- **E9** Outdated: whole document by hash, passage by quote no longer contained; other anchors never.
- **E10** Resolving without text allowed; answered = text of another account; computed.
- **E11** Check `threads` with `answered` parameter.
- **E12** Mentions are `hone:<id>` in text.
- **E13** Holder optional at submission (default: submitter); agents may draft, never submit or move.
- **E14** Only the holder answers; later answer replaces; weakening "reopen on differs" only by replacing `next` (concept adjusted); only the question's own step reopens.
- **E15** Check `answered` without parameters.
- Open: minor protocol versions and a described upgrade path (`protocol.changed`), raised 2026-12-18; ask at the end of the rewrite.

## Sources chapter (2026-12-18)

- **S1** A document source stores `hash`; it must be a hash the document had before the event (`hash-unknown`). Reason: records what was seen, offline-safe.
- **S2** The passage is an optional `quote` on the citation (documents and pages), checked against the text at that hash (`quote-missing`); a page is cited many times with different passages (concept adjusted).
- **S3** Object `page`, right `page.copy`, scope `project/<p>/page/<id>`, deletable on its own; `url` http/https, `fetched` shown never checked, `text` plain; immutable, no hash, no size limit.
- **S4** `sources` is part of document content and content hash (present only when non-empty, sorted by canonical form); `question.answered` has optional `sources`.
- **S5** Code sources come with changes.
- **S6** Kind `research` in `hone/standard`; agent-summarized is derived from events' `agent`.
- **S7** A source is checked only when found in readable scopes (kind `source-invalid`, hash, quote); otherwise shown never checked. Existence is never checked: an ID does not tell its project.
- **S8** `context.observed.source` is a `Source` or `{session}`; ticket state context entry carries `account` plus optional `source`.
- **S9** Check `hone/core/sourced` (`kinds` add, required; `min` higher, default 1; `sources-missing`).
- **S10** `page.created` (project scope, ID only) plus `page.copied` (page scope, once, `page-copied`), so deleting the page scope removes URL and text.

## Agents chapter (2026-12-18)

- **A1** Session scope `project/<p>/ticket/<t>/session/<s>` (first scope below an object scope): moves with the ticket, deletable alone; `session.created` in the ticket's scope (ID only), content in the session's scope (like pages, S10). Readable like everything below the project.
- **A2** `session.shared` appends a part (only what is new); joining conversation parts is the product format's business. Only the session's account appends (`not-session-owner`); optional `ended: true`, later parts rejected (`session-ended`). Handing over = sharing, no event, no recipient.
- **A3** Continuing by another account is a new session with `continues` (a shared session of the same ticket). One person per session.
- **A4** Every part names `agent: {product, model?}` in its payload (the agent the conversation ran with, not who wrote the event).
- **A5** `conversation: {product, format, content}`, content is UTF-8 text, opaque, never checked.
- **A6** Optional `removed`, count >= 1 of messages removed before sharing; shown, never checked.
- **A7** Forbidding the conversation is a setting (counts at position, not frozen), e.g. `sessions: {conversation: false}`, direction `false`; a part with `conversation` then rejected (`conversation-forbidden`). Fifth setting; personal layer still holds none.
- **A8** Part members, all optional, accumulate: `decisions` (texts), `questions` (IDs of questions of the project, `object-unknown`), `files` (`{path, repository?}` as anchors; partly duplicates changes, kept because changes are not always captured), `sources`.
- **A9** Optional `step` at creation, a step of the ticket's configuration (`step-unknown`, `ticket-draft`); no round. Sharing at completion is the product's duty.
- **A10** References to a session are never checked when not found (it reaches hone only when shared).
- **A11** Threads in a session's scope, without members, anchored to the session (discussion rules 6, 7, 24 extended).
- **A12** Agent documents in configuration `agents`: `instructions` (`add` array of `{title, text}`), `skills` (`add` map, entries fixed), `profiles` (`add` map, entries fixed). F2: skill = `{description, text, files?: {<path>: text}}`, paths as anchor paths, text only; profile = `{description, text}`.
- **A13** No standard plugin in this chapter.
- **A14** State `schemas/state/session.schema.json`: `session`, `ticket`, `account`, `step?`, `continues?`, `ended`, `parts` (each `agent`, `removed?`, `conversation?`), accumulated `decisions`, `questions`, `files`, `sources`. No number, no draft. Who continued is computed.
- **F1** `{session}` becomes a `Source` form (fixed state = parts accepted before the citing event, only the ID stored); found: must be a session (`source-invalid`); not found: shown. `context.observed.source` becomes plain `Source` (changes S8, tickets rule 27 and its schema/fixtures; concept §12 source table gets a row).
- Decided while writing (2026-12-19): `session.created` carries `step` and `continues` besides the ID (judged once, no content); `conversation` is `{format, content}`, its product is the part's `agent` (no duplicate); accumulated lists keep each entry once; `continues` needs only an accepted `session.created`; one `false` on the path forbids the conversation, `true` below changes nothing; check order account, end, conversation, questions, sources; duplicate session ID in a ticket `entry-taken`; resolved `agents` default `{}`; history rule 22 moves scopes below a ticket explicitly.

## Changes chapter (2026-12-19)

- **C1** Change scope `project/<p>/ticket/<t>/change/<c>`: `change.created` (ticket scope: `change`, optional `step`, `variant`) plus `change.recorded` (change scope, once). Reason: a captured piece may hold a secret, deletable alone. No change without a ticket, no number.
- **C2** File `{path, repository?, from?, to?, pieces?}`: `from`/`to` file content hashes (`sha256:` over bytes, as a tree-hash line), absent = created/removed; pieces `{before, after, above?, below?}`, no line numbers. Non-text files: hashes only. Rename = remove + create.
- **C3** Slot `change` judges `change.recorded` with the ticket's configuration; plugin `hone/core/reasons` (`agents`, `people`, `mark`, all default false): `reason-missing`, `mark-missing`. Rejected change is re-recorded with a reason by the product.
- **C4** `reason.added` (change scope): `text`, optional `replaces`, `adds-to`, `sources`; anyone with `change.record`. "Added later" computed from being its own event.
- **C5** `overwrites` on `change.recorded` (earlier changes whose text it overwrote, as the client found them; not-found shown, never checked); `replaces`/`adds-to` ⊆ `overwrites` (`mark-invalid`); mandatory mark only for the reason of `change.recorded`.
- **C6** Source form `{code: path, repository?, hash, quote?}`, shown never checked.
- **C7** `document.read` (document scope, `content` {fields, body}, `document.edit`) records a repository document's content; hash, approvals, sources, moves use the latest; `template` judges `document.status-set` of a repository document by it (D7 resolved without working copy).
- **C8** Thread anchors: change scope (none = the change, `quote` = passage of the pieces' after-text); ticket scope `code`+`repository?`+`hash`+`quote?` (never checked, never outdated).
- **C9** `code.reviewed` (ticket scope: `working-copy`, `decision`, optional `step`), new right `code.approve`, event of weight; `approvals` param `code` (default false).
- **C10** Optional base working copy at `/base`: `CheckInput.base`, `check.recorded.base`, `public_api` input `base` (Q86 resolved).
- **C11** design-1 gates: `documents` rule (`kind`, `statuses?`, `min`) replaces artifact-exists/status-is; check `hone/core/api` (facts `api-changed`, `api-unchecked`) plus rule `hone/core/bound` (`anchored`, `binding`, `api`) replace change-needs-binding and public-api-has-decision; module-anchors-resolve dropped (code graph, product). Reason (Q11b): checks cannot read hone's documents; facts carry measurements to rules.
- **C12** A change of a step recorded after its completion makes the step changed since completion.
- Decided while writing (2026-12-19): account/agent of a change = those of `change.recorded` (no owner check, like pages); `file-repeated`; check order recording, files, marks, sources, then slot; slot `change` not run for a ticket without configuration; `reason.added` order recording, marks, sources; `document.read` code `document-in-hone`; known content = latest read, else content at move into repository, else none (no hash, no approval, template judges as empty); moving into hone no longer compares with a recorded hash; template judges `document.status-set` of every document; document state `content` for repository documents = known content; `documents` counts docs of the step with statuses (no "all have status" variant); `bound` hit rules from design-1 gates rule 19, changes of a step = naming the step or none, not of a rejected variant; `api` facts both always present with a base, `unparsable` per path, host answers `unsupported` (new `PublicApiOutput` form); approvals code: decision per account = latest review naming the step or none, `others` excludes accounts of any change of the ticket, findings after documents, no object; `reason-missing` meaning widened in workflow instead of a duplicate; threads check also considers change scopes; `code` thread anchor never checked; `RuleInput.slot` gains `change`.
- Fixed while writing: history.md session row outside the scope table and rules 15/16 glued (broken in the agents commit).

## End of the rewrite (2026-12-19)

- **R2** Protocol versions stay integers; each version's specification lists its changes from the previous one (the upgrade path); no minor versions.
- **R3** State for accounts, layers, members, roles, and groups: next step, before the port.
- **R4** Suite `schemas/tests/resolve/<case>.json`: `layers` (configurations top-down), optional `personal`, `expected` with `resolved` and `origins` or the conflict codes in order; in the same step as R3.
- **R5** `unblocked` keeps showing blockers of read projects without checking them; revisit with es-dcb O14.
- **R1** Moving a layer: `layer.moved` (old parent scope, `layer`, `parent`, reason; right on old parent; `layer-unknown`, `layer-same`) plus `layer.arrived` (new parent scope, `layer`, `kind`, `from`; right on new parent; `project-leaf`, `layer-cycle`); completes at arrival, `move-missing` where the new side reads the old parent, otherwise the store checks; paths change at completion, no events move. Reason: lowest-common-layer variant cannot verify paths below that layer. New es-dcb request: change READ at one position for a moved layer.

## State of accounts and layers, resolve suite (2026-12-19)

- **R3.1** Top layer state has kind `tenant` and carries `protocol` and `authority`; no separate tenant object.
- **R3.2** Personal layer is a layer state with kind `personal`, only `configuration`.
- **R3.3** `tenant.created` also makes the creator a member of the top layer and is the certificate of its first device.
- **R3.4** Layer move state: flat optional `leaving` (new parent of an uncompleted `layer.moved`) and `arrival` (scope layer of an accepted, uncompleted `layer.arrived`); `parent` changes at completion.
- **R3.5** `role.restricted` replaces the same layer's earlier restriction of the role; an empty list lifts it (payload `minItems` dropped).
- **R3.6** Assignments, restrictions, and groups naming a role or group no longer defined stay in the layer state, dormant; they count again once a layer of the path defines it.
- **R3.7** New codes `member-exists`, `member-unknown`, `group-unknown`, `role-unknown`; tenancy gets a codes table; `assignment-exists`/`assignment-unknown` (workflow) and `move-missing` (tickets) widened instead of redefined.
- **R3.8** Account state: `account`, `kind`, `name`, `active`, valid `keys` in order, `devices` map (`key`, `name?`, `certified`); revoked keys and devices left out.
- **R4.1** Resolve case: `packages` map hash -> `{manifest, configuration?}` taken as given; `layers` `[{layer, configuration}]` top-down; `personal` same form.
- **R4.2** `expected`: `resolved` + `origins` + `conflicts?` (`{pointer, layer}`, by lower layer then pointer bytes), or `codes`.
- **R4.3** Resolved `kinds`, `slots`, `languages` default `{}`; a slot without a plugin accepts every event; without `done` plugin every accepted statement completes the step with its outcome; step `done` stays as merged without slot `done`.
- **R4.4** (Q12) Source of an effective value: package or layer; entries inside a taken value wherever the source differs from the nearest enclosing value.
- **R4.5** (Q13) Done merge origins: step's `done` gets the origin of the slot's `params`, entries below the params repeated below it, merge entries with the step's former origin as lower layer; absent `done` counts as empty.
- Decided while writing: `tighten` values in `layer.schema.json` are JSON booleans (four were strings); resolved schema gains `default` keywords that were only prose (Step `checks`, `skip`, `reject`; Kind `statuses`, `schema`, `template` with `strict`, `fields`, `sections`, a section's `required` true, `storage` hone); defaults are written out in nested objects too; state lists: `members` sorted, `assignments` sorted by role, accounts before groups; group accounts and role rights as written; `reserved` = key given up by the latest key-changing `project.renamed`; a resolve reader takes every plugin as of the kind its place needs (`plugin-kind` not covered by the suite); resolve suite level Node.
- Open: state of a deleted project (scope.deleted of a project scope) not defined; identity has no codes table.

## Leftovers before the port (2026-12-21)

- **L1** An object has the ID of the event that creates it; the creating payload no longer names it; `entry-taken` is gone. Reason: a node cannot see an ID used in a branch it cannot read, so a copied project ID would share the project's scope; the store refuses a second event ID without reading content. `tenant.created`: the tenant has the event's ID, only the first account and device have IDs of their own (the account's counts as given, `id-taken`). `device.requested` keeps naming the device.
- **L2** `project-key.claimed` {key, project} in `tenant`, any account, no right (rights of lower layers are not readable there); `project.created`/`project.renamed` take only a key claimed for the project (`project-key-unclaimed`); a second claim is `project-key-taken`. Everyone sees every key.
- **L3** A claimed key belongs to its project for good; `reserved` is gone; the top layer's state holds `project-keys`.
- **L4** Deleting a project deletes `project/<id>` and `layer/<id>`; its state keeps `layer`, `kind`, `key`, `parent`, `deleted`.
- **L5** Every account reads `tenant`, the top layer, and the personal layers; history rule 16 says so (it lacked the top layer for `tenant` events and the personal layers for snapshots).
- **L6** Layer state `arrivals`: every arrival since the latest completed move that did not complete, by position.
- **L7** Packages of one layer join: maps key by key, `add` arrays in the order of the packages' names; the same entry or value twice is `package-conflict`, also with equal content.
- **L8** The skill `hone-step` is rewritten: ask, show, approve, build, report, commit.
- Decided while writing: `reads-invalid` and `project-invalid` check for a claimed key, because no node of one project can read whether another exists; a deleted project is no child any more (`layer-unknown`) and its moves do not complete; the source of a collection several packages fill is the first package by name; history rule 25 gains the missing store duties (path change of a move, duplicate IDs, content by hash, taking over a history, removing data whose right to read is lost); codes tables for identity and history; the approvals fixtures `role` and `role-held` wrote roles and members in `project/<id>` instead of `layer/<id>`; the first name of a deleted project stays readable in its `project.created` in the parent's scope.

## Port (2026-12-21)

- **PT1** Step 2 includes judging identity and tenancy; the rest of the node, the new command line, and deleting design-1 become a step of their own before the GUI.
- **PT2** SQLite, one file per tenant, for the local store, the server, and the replica on a device; export as NDJSON.
- **PT3** Login at the server with the device key (challenge), no tokens; the server's configuration lists the SSH keys that may create a tenant.
- **PT4** design-1 stays beside the new crates and is deleted once the new command line covers tickets and documents.
- Design: `.scratch/port-design.md`, approved 2026-12-21, with test vectors of real signatures in commit 4.

## Project keys after the security review (2026-12-21)

Replaces L2 where they differ.

- **K1** `project.created` has no key. The project is created first, then `project-key.claimed` for it, then the project takes the key with `project.renamed`. `key` is optional in the state of a project. Reason: a claim before the creation revealed the project's ID, and any event with that ID made the store refuse the project.
- **K2** Claiming needs the right `project-key.claim`, which counts only on the top layer. Every account holds it by default; the top layer can restrict it. Claimed keys do not become free again.
- **K3** The role `account`, held by every account of the tenant, member or not, if the top layer defines it. It is defined only there and contains only rights that count only there.
- Decided while writing: the code `account-role-invalid`, which wins over `role-defined-above`; `hone/core` leaves `project-key.claim` out of `member`, so that emptying `account` is enough to restrict claiming; the order "create, then claim" binds the writer and is checked by no node, because not every node can read whether the project exists; a project without a key cannot be named in `reads` and cannot be the target of a moved ticket (both rules check for a claimed key).
- Limit: an account that is no member of the top layer cannot be given `project-key.claim` alone, as with `account.create` before; only everyone or members of the top layer.

## Building the port, commits 1 to 3 (2026-12-21)

Decided while building; the interface in `port-design.md` differs in these points:

- **P1** `submit` answers for the whole batch: `Waiting`, `Positioned(positions)`, or `Refused(refusal)` with the event that caused it. `unsettled` lists batches, not events.
- **P2** Events of the batch itself never fail its condition, so submitting again after a lost answer works.
- **P3** A selection entry is `Only(scope)` or `Within(scope)`.
- **P4** `Effect::Erase` carries `remains`, data the node gets back at that position. Without it, a node that restarts after a deletion could not compute the key of a deleted project or the verdicts of the erased events. It stays on this machine and is not sent to other nodes.
- **P5** `Revision::continues` says whether only later records came in; otherwise (a newly readable project) a reader starts again.
- **P6** `Record` has no verdict member. It is needed only for moved tickets and checkpoints, which belong to the next step.
- **P7** Largest event: 1 MiB of canonical form (`Refusal::TooLarge`). A product limit, not in the specification.
- **P8** An event whose envelope is invalid never reaches a store of hone: `Event` cannot be built from it. An unknown type or an invalid payload gets a position and is rejected there.
- **P9** `parse_json` rejects duplicate keys, fractions, exponents, and integers beyond 2^53-1, which `serde_json` accepts silently.
- **P10** The history file is readable only by its owner (0600).

Tried out: `ssh-key` 0.7.1 (feature `mldsa44-ed25519`) verifies all five key types; four with signatures of OpenSSH 10.6, `sk-ssh-ed25519@openssh.com` with a constructed one that `ssh-keygen -Y verify` accepts too. Both accept an `sk` signature without the touch flag; whether hone requires the touch is open. One submission takes about 14 ms on the disk of this machine (synchronous = FULL, encrypted btrfs), so about 70 single submissions per second.

## Building the port, commits 4 and 5 (2026-12-21)

Answered:

- **N1** A signature of an `sk-ssh-ed25519@openssh.com` key without the touch is `signature-invalid`.
- **N2** `last-manager` counts only active accounts with a valid SSH key and also covers `account.deactivated` and `key.revoked`.
- **N3** Revoking a key that is not registered to the account is `key-unregistered`; `key-unknown` keeps its meaning.

Decided while building:

- **N4** A second `tenant.created` is `tenant-exists`. A malformed or too short key in a payload is `key-invalid`.
- **N5** A missing authority signature is `signature-invalid`; a device never requested is `device-unknown`, before any signature is checked.
- **N6** Every signature an event carries must verify, also one its type does not require.
- **N7** `x-` events in `tenant` need membership of the top layer, in a personal layer only its account writes them.
- **N8** `layer.renamed` on a project and `project.renamed` on a layer are `scope-mismatch`, like every event but `layer.configured` and `x-` in a personal layer.
- **N9** Ed25519 is verified strictly (no keys of small order), so that nodes cannot disagree.
- **N10** `layer.moved` of an unknown child is `layer-unknown` before the right is checked, because the right depends on the kind of the child.
- **N11** A node with a partial view answers `Undecided` where it cannot see the creation of a layer or whether a move completed. Gap of the specification: after a move between branches a member of the new parent alone cannot judge the moved layer's events. To be closed with checkpoints.
- Limit: `signatures.ssh` and `weight` do not count yet, because configurations are not judged.
- Security review of commits 2 and 3: data outside the data model makes no `Event`; an erasure is applied once; a condition follows moves and fails on a move after its position.

## Building the port, commit 6 (2026-12-21)

Product decisions made while building `hone-server`; none touches the protocol:

- **S1** No session secret. The login gives a public session name for one hour, kept in memory; the device signs every request over server address, session, number, method, path, and body hash. Each number counts once.
- **S2** The login names the server's address and the tenant, so that a malicious server cannot use the answer at another one. The configuration therefore has `url`.
- **S3** Configuration: `listen`, `url`, `data`, `creators` (SSH keys). TLS comes from a proxy in front.
- **S4** The server refuses before a position (`not-allowed`): events of another device or account, in a scope the account cannot read, or in another account's personal layer. A batch may write in the layer or project it creates. Everything else gets a position and its verdict there.
- **S5** `device.requested` is taken without a login, but only when it would be accepted, because anybody can send one.
- **S6** A condition over a scope the account cannot read fails, so that it reveals nothing.
- **S7** New events are heard through a read that waits up to 30 seconds, not through a stream of its own. A read also names every readable scope, so that a device notices gained and lost rights.
- **S8** Content by hash goes to every certified device of the tenant, whatever its rights; events in readable scopes name the hashes.
- **S9** Limits: 16 MiB per request, 100 events per page, 16 sessions per device.
- For commit 7: whoever knows the `tenant.created` of a tenant that a listed key created could place it on the server before the real history arrives. Taking over should therefore accept a tenant whose history on the server is a beginning of the uploaded one.
- Limit: a node judges a tenant's whole history again when the server starts and the tenant is first used.

## Building the port, commits 7 and 8 (2026-12-21)

Answered:

- **R1** Bringing a history to a server needs a fresh signature of a listed SSH key over the server's address, the tenant, and the hashes of all parts. Positions and times are not signed otherwise, so whoever holds a copy could have placed a shortened history. The rule "only a server that does not have the tenant" stays.
- **R2** One way to a server: the endpoint that created a tenant from its first event is gone. A tenant is created on the machine and moved, in one command.
- **R3** A history with erased records moves; the server leaves the verdicts of the erased events open until checkpoints. No other verdict depends on them, because nothing outside a project reads its inside.
- **R4** A device the server turns away keeps its copy and its waiting events and says so. Rights lost while the device is let in still remove the scopes.

Decided while building:

- **R5** The listed key that signs a move need not belong to an account of the tenant.
- **R6** While a history moves, the file gives no positions. A decline gives them back. Where the connection breaks at the last part, the file stays shut until moving is tried again, because the server may have the history. Then only `tenant-exists` and `rejected` give the positions back.
- **R7** The server remembers the hash of the announcement, so that the same move is answered as complete, also after others wrote on.
- **R8** Parts of about 4 MiB, sent without a login: the signed announcement names their hashes. Unfinished moves are lost when the server restarts and begin again.
- **R9** An empty event is accepted only in a deleted layer or project.
- **R10** A lost scope is deleted with its records, not only emptied; a gained one is collected beside the records and appears whole. Both make `Revision::continues` false.
- **R11** A read names the last record of the copy; the server declines with `another-history` where it has another one there. The way out is a new copy.
- **R12** A batch that has its positions keeps them when submitted again, although its condition would fail now.
- **R13** Largest batch 15 MiB, largest content 16 MiB, for both adapters.
- **R14** The process that exchanges holds a lock on `<file>-sync`; content goes to the server before events; a request of a device goes without a login, and an invalid one ends as `NotAllowed`.
- **R15** `StoreError::HandedOver` and `StoreError::Unreachable`; `content` asks the server where the copy lacks it. The file format is 2.
- **R16** `hone-next`: one home directory per device and tenant, keys in `context.json` (0600), SSH signatures by `ssh-keygen` (agent and security keys work). It does not submit what it would reject itself.
- Fixed: opening a history twice in one process dropped the locks of SQLite. A batch that named a creation of the past could write in a project its account no longer reads (found by the security review).
- Limit: a device that loses a project by its deletion before it judged the deletion lacks the project's key in its state, like a device that joins later. Checkpoints close it.
- Limit: nothing stops moving to a second server while the end of a move to the first is open.

## Step 3, part 1: configuration and packages (2026-12-22)

Answered (design, see `.scratch/judge-design.md`): J1 to J14.

Answered while building:

- **J15** `Slots` is marked `tighten: add`: a lower layer fills a slot that no layer above fills.
- **J16** A plugin's resolved form carries the params its layer states; defaults are written out only where the merge takes it because the upper value is absent. `params-invalid` judges the stated params with every default written out.
- **J17** `tighten` and `default` are found through `properties`, `patternProperties`, `additionalProperties` (where neither names the key), `prefixItems`, `items`, followed through `$ref` and `allOf`; a `default` also in `then`/`else` by whether the value matches `if`. Never through `anyOf`, `oneOf`, `not`, `dependentSchemas` (configuration rule 7).
- **J18** Outside a character class `^` and `$` stand only as anchors; the characters are `\^` and `[$]` (data rule 22.5).
- **J19** A `$ref` names a schema only at a place the 2020-12 keywords holding schemas reach; `#/definitions/x` is outside the profile (data rule 22.3).
- **J20** Judging a personal layer's `layer.configured` does not resolve its plugin names; tickets do (configuration rule 16).

Decided while writing the spec (from the previous handover): a package's tree hash is the SHA-256 of its listing, the store keeps the listing under it and each file under its own hash; events in `tenant` or a personal layer count the top layer's `weight`; a personal layer adopts only packages without plugins; the order of the checks of `layer.configured` (configuration rule 16); the `$ref` circle rule; test-case key `outside`; `formats.rs` accepts the pointer `""` in conflicts.

Decided while building `hone-configuration` (protocol-visible, listed for review):

- **B1** Entry points are exported functions of type `[] -> [i32]`; their names without `x-` must be exactly the set of one kind. Other exports (memory, globals, functions of other types) do not count.
- **B2** A parameter schema MUST have `"type": "object"` at its root ("instances are objects"); every `tighten` in it MUST name a direction of rule 7.
- **B3** A plugin without `params` takes no parameters: its params must be the empty object.
- **B4** A JSON Schema in a package's `config.yaml` outside the profile makes the package invalid (`package-invalid`).
- **B5** A quantifier `{n,m}` with `m < n` is outside the profile; a pattern the engine cannot compile (size) is outside too.
- **B6** `dependency-missing` looks at the nearest layer of the path (the judged layer first) that adopts the dependency.
- **B7** Limits for `capability-forbidden` of a `layer.configured` include the judged layer's new `capabilities`; values that loosen a limit above are ignored, as the merge keeps the upper value.
- **B8** The first default in the order: the place itself, then its `$ref`, then `allOf` members, then `then`/`else`.
- **B9** Two entries of `languages` that name the same plugin share its extensions: `extension-taken`.
- **B10** `resolved-invalid` names the first violation the validator reports; its pointer is only in the message.
- **B11** When the personal layer and the path alone both fail or are inconsistent, the resolution with the personal layer stands (its failure or inconsistency).
- **B12** `date-time` in a schema accepts times before 1970 (unlike event times); `date` checks the calendar.

Not done yet: commits 4 and 5 of part 1 (`hone-node` judges `layer.configured` and `package.approved`; `hone-server` J2/J3).
