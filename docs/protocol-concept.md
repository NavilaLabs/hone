# hone protocol: concept

Status: draft, as of 2026-12-22. This concept replaces the design tagged `design-1`. It is the source for the normative specification in `spec/` and the schemas in `schemas/`. Where a chapter exists, it wins over this concept.

## 1. Goal

hone is a project management system for software teams that work with AI agents: tickets, steps, documents, knowledge, and the reasons behind code. It consists of an open **protocol** and a reference implementation of it. It works standalone and syncs with existing ticket systems.

The protocol describes the data and the rules every implementation shares: the objects of a project and their history, the order in which that history is decided, the configuration in layers, the checks and the process logic as plugins, permissions, and the parts of working with agents that several people and tools must agree on. Anyone may implement it. Anyone can build their own client against a hone server or their own server for hone clients.

hone is for everyone: a single developer, a small team, a large company. It starts loose and can be tightened step by step: checks before and after a step, rules, permissions, layers. Nothing is enforced until someone configures it. A single developer can use hone next to Jira or GitHub without the rest of the team; the whole team can adopt it later.

Everything is open source: the specification, the reference implementation, the server, and the user interface. hone is free to use. There is no commercial edition and therefore no open-core boundary.

**The protocol is not:**

- a protocol for talking to an agent. MCP and ACP exist for that, and hone uses them in its product. The protocol defines only what agents leave in a project: shared sessions, actions on behalf of a person, questions, and reasons (Section 13).
- a version control system. It knows no commits and no branches and works the same with Git, another system, or none (Section 14).
- a metric or a code graph. Measurements, the code graph, and the infrastructure view are product (see the product concept, `docs/product-concept.md`).

## 2. Principles

1. **Loose by default, tightenable.** Without configuration, everything is allowed and nothing is checked. Every rule is something a layer switches on.
2. **Layers only tighten.** Configuration comes from a tree of layers. A lower layer may add and tighten, never loosen what a layer above set. Whoever needs more gets it from the layer that set the limit, as a recorded exception for one ticket or one step (Sections 4 and 6).
3. **hone holds the project, the repository holds the code.** Tickets, configuration, permissions, comments, and documents live in hone. The repository holds only code and the documents of the kinds a layer deliberately puts there, which are then treated like code (Section 10). Keeping everything in the repository made permissions, visibility, and live collaboration impossible.
4. **Nothing is lost.** Every action is an event in the history, and events are never changed. Undoing is a new event. There is no reset of a ticket to an earlier point. Deleting is explicit, with permission and a reason, and the deletion itself stays in the history (Section 5).
5. **Decided at one position.** All events of a tenant have one order. Whether an action counts is decided by the rules at its position in that order, and every node computes the same verdict. That is what makes permissions and checks hold for everyone (Section 5).
6. **Checkable without AI.** Every rule of the protocol is deterministic. Rules over the history run on every node with the same result. Checks over a working copy (tests, compiling) run on one node, which records the result; a rule decides whether that result counts (Section 9).
7. **Data in the protocol, logic in plugins.** The protocol defines data formats and slots. Every decision about the process (what follows a step, when a step is done, which check applies) fills a slot with a WebAssembly plugin. hone ships standard plugins for every slot; a layer may replace them. Only a small core has no slot (Section 9).
8. **Works alone, a server for teams.** A single person runs hone on their machine without a server. Once several people collaborate, a server orders their events and makes the work real-time (Section 5).
9. **Accounts act, agents act for people.** Every event names the account responsible: a person or a bot. An agent acts on behalf of a person and may at most do what that person may (Section 4).
10. **Frozen per ticket.** A ticket follows the configuration it was started with. A change of the rules reaches a running ticket only when someone switches it deliberately (Section 6).
11. **Extensible without breaking the core.** Unknown fields are preserved. Custom extensions live in the namespace `x-<name>`.
12. **Versioned.** Data states the protocol version it follows.

## 3. Overview

### Objects

| Object         | What it is                                                                                                    | Section |
| -------------- | ------------------------------------------------------------------------------------------------------------- | ------- |
| Tenant         | One isolated world: its own accounts, layers, projects, and history. Nothing crosses tenants                  | 4       |
| Layer          | A level of configuration in a tree (for example company, department, team); a person has a layer of their own | 4, 6    |
| Project        | The lowest layer of a branch; the only layer that owns data: tickets, documents, and their history            | 4       |
| Ticket         | A unit of work with a number, fields, relations, and a profile                                                | 7       |
| Step, profile  | A step is a reusable building block of work; a profile is the workflow of steps for a kind of ticket          | 8       |
| Variant        | One of several alternatives side by side within a step                                                        | 8       |
| Document       | Specifications, decisions, modules, and any other kind a layer defines; stored in hone or in the repository   | 10      |
| Comment thread | A discussion anchored to any object                                                                           | 11      |
| Question       | An open question with a holder, a priority, and the assumption in effect until it is answered                 | 11      |
| Source         | A reference with a fixed state: a document version, code, a comment, an answer, a copy of a web page          | 12      |
| Session        | The shared context of agent work on a ticket                                                                  | 13      |
| Change         | Pieces of text changed in files at one go, anchored by content, with references and an optional reason        | 14      |
| Plugin         | A WebAssembly module that fills a slot of the process logic or checks a working copy, delivered in a package  | 9       |

### IDs and numbers

Every object (a ticket, a document, a question, a comment thread, a variant, a change, and so on) has an **ID**: the ID of the event that creates it, a UUIDv7 (RFC 9562) created by the writing device. It is the internal key; references store it, and it never changes, and nobody has to read or type it. The store refuses a second event with the same ID without reading its content, so no two objects ever share an ID or a scope, not even where someone copies the ID of a project they may not read. Only the creation of a tenant names further IDs, of the first account and its device.

People refer to objects by **number**. A rule assigns the next number at the object's position (Section 5), so numbers are unique without coordination. Each kind of object counts on its own:

| Object   | Counted per               | Shown as                                          |
| -------- | ------------------------- | ------------------------------------------------- |
| Ticket   | project                   | `#42`, across projects `webshop#42`               |
| Question | project                   | `Q 7`, across projects `webshop Q 7`              |
| Document | project and document kind | `ADR 12`, with the label of its kind (Section 10) |

So ticket 1, question 1, and ADR 1 exist side by side. An object gets its number when it is submitted (see Drafts); a draft, and an object submitted offline until it has its position, has none. Because references store IDs, renaming a project's key or a kind's label changes only how references are shown. How a person types a reference in text is the product's business.

### Drafts

A ticket, a document, and a question an agent asks begin as a **draft**: an object that is visible to everyone who may read its project and is marked as a draft, that has no number, and that no rule of its configuration judges yet. Others may comment on it and ask questions about it before it counts, so feedback comes before required fields are filled. The object counts once it is **submitted**: submitting writes the record that gives it its number, and only then are required fields and the other rules of its configuration checked (Sections 7, 10, 11). Creating an object directly is drafting and submitting at once, so nobody has to use drafts. A draft never submitted takes no number; it is removed by deleting its scope (Section 5). A draft that only its author sees lives on the author's device and is the product's business, like a session not yet shared (Section 13).

A draft is not a variant: variants are alternatives inside a step, of which one is chosen (Section 8); a draft is the stage before an object counts.

### Protocol and product

| Protocol (normative)                                                                                   | Product (not normative)                                                                     |
| ------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------- |
| Data formats of every object and event                                                                 | Command line, desktop GUI, server administration                                            |
| The order of events and how rules are judged at a position; what hone needs from the store below       | The event store and its transport until es-dcb's wire format is stable                      |
| Layers, the resolved configuration, and the rule "only tighten"                                        | Where configuration is edited and how it is shown                                           |
| Identity, roles, rights for acting and seeing, exceptions                                              | Login flows, contexts and credentials on a device, company login (SSO)                      |
| Slots, the plugin contract, capabilities, packages and their manifest                                  | The plugin runtime, the standard plugins' implementation, a catalog                         |
| Shared sessions, actions on behalf of a person, questions, reasons, agent documents, the per-step rule | The agents themselves, connecting them (MCP, ACP), translating their session formats        |
| Changes and how they are anchored                                                                      | Capturing changes, finding anchored lines again, linking changes to commits                 |
|                                                                                                        | Connectors to Jira, GitHub, and others; code graph, measurements, infrastructure, cartogram |

The rule behind the line: whatever two implementations or two nodes must agree on to compute the same state is protocol. A rule that needs Git, a specific ticket system, a specific agent, or a specific server product belongs to the product. The product side is described in its own document, `docs/product-concept.md`; this concept describes only the protocol.

## 4. Tenant, layers, accounts, and rights

### Tenant, layers, projects

A **tenant** is one isolated world: a company, a client, or a single person. It has its own accounts, layers, projects, and history. Nothing crosses tenants: no reference, no configuration, no event.

Within a tenant, **layers** form a tree of any depth, for example Acme → department Payments → team A. The tenant itself is the top layer. A layer carries configuration (Section 6), members, groups, and roles. A **project** is the lowest layer of its branch: it hangs at exactly one layer and has configuration, members, groups, and roles like any layer, and it is the only layer that owns data. Tickets, documents, and their history belong to exactly one project. Configuration and agent documents flow down from the layers above a project; data does not flow anywhere.

A project has a **key** for display (`webshop#42`). Because no layer reads the projects of another branch, a key is claimed in the scope `tenant`, which every account reads. A project is first created without a key, then a key is claimed for it, then the project takes it. The other way around, a claim would tell everyone the project's ID before the project exists, and someone else could take that ID and leave the key lost. A key belongs to its project for good, also after the project takes another key or is deleted, so an old `webshop#42` never means another project's ticket. Claiming needs the right `project-key.claim`, which every account holds until the top layer restricts it. Everyone in the tenant sees every key, but not what the project is called or holds.

Every person also has a **personal layer**. It applies to the tickets that person starts, is frozen with them like every other layer (Section 6), and is shown in the ticket as a layer of its own ("personal: Ben"). It may only tighten, like any layer ("always a test step for me"). It does not apply to steps the person works on in other people's tickets, because a running ticket would then change with whoever happens to work on it.

Moving a layer or project to another place in the tree takes two events, like moving a ticket: its old parent lets it go, its new parent takes it in, each with its own rights, and each side judges only what it can read. The move completes when the new parent takes it in; from then on everything below it reads its new path. It changes which layers apply to new tickets. Running tickets keep their frozen configuration until someone switches them.

### Accounts, devices, and agents

An **account** is an identity of the tenant with one or more registered SSH public keys. One key may be used on several devices (for example through a synchronized SSH agent), or each device may have its own. Rights always belong to an account. An account is either:

- a **person**: a human, or
- a **bot**: automation without a human, such as a CI server or a bot that sets the ticket status. The history marks its events as a bot's.

Every **device** has a device key of its own. On the first login on a device, the account confirms with their SSH key that this device acts for them; from that confirmation the device gets a certificate signed by the tenant's authority. Who holds the authority key is the product's business: a single person holds it themselves, a team an administrator, never the server that orders the events. A lost device is revoked; what it signed before stays valid.

**Signatures.** The device signs every event, so every node can follow each event to a device and from the device to the account's SSH key. Events of weight carry, in addition, a fresh signature with the account's SSH key itself:

- granting or using an exception,
- approving, and setting a document's status,
- completing a step,
- changing roles, role assignments, members, or groups,
- changing a layer's configuration,
- deleting, moving a layer or project, and moving a ticket to another project,
- registering or revoking a key or a device.

A layer may add event types to this list, never remove any. Signing every event with the SSH key directly, as Git signs a commit, was rejected: editing a document live writes many events, and a hardware key that needs a touch per signature would become unusable.

**Agents.** An agent always acts on behalf of a person. Every event names the person and, where an agent acted, the agent: its product and, if known, its model ("Claude Code for Ben"). An agent works through the device of its person and never holds the person's SSH key. So it can write only events that need no direct SSH signature, and it may at most do what its person may. Two rules narrow that further: an agent never grants or uses an exception, and an agent completes a step alone only where the step allows it (Section 8); such a completion carries the device's signature and names the agent.

**Algorithms.** Every signature names its algorithm. Version 1 allows these SSH key types: `ssh-mldsa44-ed25519` (hybrid, safe against quantum computers, recommended), `ssh-ed25519`, `sk-ssh-ed25519@openssh.com`, `ecdsa-sha2-nistp384`, and RSA with at least 3072 bits (`rsa-sha2-512`). NIST P-256 is not allowed: it is suspected to be weaker than assumed, and browsers stop trusting it in 2027. A signature of a security key (`sk-ssh-ed25519@openssh.com`) counts only when somebody touched the key, which the signature itself records; otherwise a program on the machine could sign without anybody noticing. Device keys and the authority key are Ed25519, like the node keys of es-dcb. The top layer may tighten the list by removing algorithms, for example to hybrid keys only; when an algorithm is broken, it is removed without changing the protocol. It cannot remove the last type with which an account that manages its members can still sign: otherwise nobody could sign the change that takes it back. Limit: until device keys can be switched, a break of Ed25519 would make device signatures forgeable; events of weight still carry the account's SSH signature.

**Managing accounts.** An account with `account.create` creates accounts; an account with `account.manage` registers and revokes keys and devices of other accounts and deactivates accounts, for example when a key is lost or a person leaves. Every account manages its own keys and devices.

Logging in with a company identity (SSO) can be added by the product as an extension; it ends in the same keys and certificates.

### Members and groups

A **member** is an account that belongs to a layer. Membership covers everything below: whoever is a member of a layer is a member of every layer and project below it. A member of the top layer is therefore a member of everything.

Any layer may define **groups** of accounts (for example "security team"). A group applies to the layer that defines it and everything below; a lower layer may define groups of its own.

Whoever creates a tenant holds every right on the top layer, including naming who may grant exceptions. Everyone else gets their rights from there. A single person is thereby responsible for everything without setting anything up.

### Roles and rights

**Rights** say what an account may do and see. Each right names the object it acts on (Section 3) and the action, as `<object>.<action>`, so a tenant can be as fine-grained as it wants; roles bundle rights. The protocol defines a fixed list, checked by the core:

| Right                         | Allows                                                                                         |
| ----------------------------- | ---------------------------------------------------------------------------------------------- |
| `account.create`              | Creating an account                                                                            |
| `account.manage`              | Registering and revoking other accounts' keys and devices, deactivating accounts               |
| `layer.read`                  | Reading a layer that is not on one's own path: its configuration, members, groups, and roles   |
| `layer.create`                | Creating a layer below                                                                         |
| `layer.configure`             | Changing a layer's configuration (Section 6)                                                   |
| `layer.manage-members`        | Managing a layer's members and groups and assigning roles in it                                |
| `plugin.approve`              | Approving a plugin package and its capabilities (Section 9)                                    |
| `exception.grant`             | Granting an exception to the rules of a layer                                                  |
| `project.create`              | Creating a project at a layer                                                                  |
| `project.read`                | Reading a project: its tickets, documents, comments, questions, sessions, and changes          |
| `project-key.claim`           | Claiming a key for a project, which it keeps for good                                          |
| `ticket.create`               | Starting a ticket                                                                              |
| `ticket.edit`                 | Changing a ticket's title, description, fields, status, and relations                          |
| `ticket.move`                 | Moving a ticket to another project (Section 7)                                                 |
| `ticket.extend`               | Adding steps, checks, or required fields to a single ticket (Section 6)                        |
| `ticket.switch-profile`       | Switching a running ticket to another profile (Section 8)                                      |
| `ticket.update-configuration` | Switching a running ticket to the current configuration (Section 6)                            |
| `time.record`                 | Recording time                                                                                 |
| `step.complete`               | Completing a step                                                                              |
| `step.skip`                   | Skipping a step                                                                                |
| `variant.approve`             | Approving or rejecting a variant (Section 8)                                                   |
| `document.create`             | Creating a document                                                                            |
| `document.edit`               | Editing a document                                                                             |
| `document.approve`            | Approving a document or requesting changes (Section 11), setting a binding status (Section 10) |
| `comment.write`               | Opening, answering, resolving, and reopening comment threads                                   |
| `question.ask`                | Asking and answering questions                                                                 |
| `question.move`               | Moving a question to another holder (Section 11)                                               |
| `page.copy`                   | Keeping a copy of a web page (Section 12)                                                      |
| `session.write`               | Storing and continuing a ticket's sessions (Section 13)                                        |
| `change.record`               | Recording changes and their reasons (Section 14)                                               |
| `code.approve`                | Approving the code of a working copy or requesting changes (Section 11)                        |
| `check.record`                | Recording the result of a check over a working copy (Section 9)                                |
| `scope.delete`                | Deleting a scope explicitly (Section 5)                                                        |
| `checkpoint.provide`          | Providing checkpoints to nodes that join after a deletion (Section 5)                          |

Custom rights live in the namespace `x-<name>` (for example `x-deploy`). The core does not interpret them; rule plugins read them (Section 9).

A **role** bundles rights (for example "architect": `project.read`, `document.edit`, `document.approve`). A layer defines roles and assigns them to accounts or groups for itself and everything below it. A lower layer may take rights away from a role defined above, never add any. It may assign roles to its own members for its own subtree, with `layer.manage-members`: if Acme says "only architects approve", team A may still decide that Ben is an architect in team A, and Acme's rule holds unchanged. `exception.grant` is the one right a lower layer can never assign: only the layer whose rule it concerns names who holds it.

**Default.** The package `hone/core` (Section 6) ships the role `member` with every right except `exception.grant`, which always needs someone named for it, `project-key.claim`, and `checkpoint.provide`, which only the server's bot holds by default (Section 5), and every member holds it. That is what "loose by default" means for permissions. The top layer adopting `hone/core` may change `member` or replace it with roles of its own; below, layers may only take rights away from it. Without `member`, a member holds only the roles assigned to them.

`hone/core` also ships the role `account`, which every account of the tenant holds, member of the top layer or not. It may contain only rights that count for the whole tenant (`account.create`, `account.manage`, `project-key.claim`, `checkpoint.provide`), so it never lets anyone see a project, and only the top layer defines it. It ships with `project-key.claim`: whoever may create a project in a team can also give it a key. A top layer that wants fewer people to claim keys takes the right out of it; keys claimed before stay claimed.

### Seeing

Seeing works through scopes (Section 5): `project.read` on a project means holding what is needed to read it. A ticket with its sessions, comments, and questions is visible to everyone who may read its project. There is no visibility below a project. Work that only some may see, for example security tickets visible only to the security team, belongs to a **project of its own** with its own members; there may be as many such projects as needed. Such a project may name the projects it works on, so that its rules read their decisions and modules (Section 7). A ticket that turns confidential later is moved there (Section 7), and hone shows who could see it until then. Those accounts keep what they already received, but see nothing new.

Revoking `project.read` stops new content, never content already delivered. hone's engine deletes what a device holds of a scope once it loses the right to read it. That is a courtesy of a cooperating engine, not a guarantee: a modified client or a copy keeps the data.

### Exceptions

A layer's rule can be loosened only by an **exception**, for one ticket or one step, never in a layer's configuration. The layer that set a rule names who may grant exceptions to it (with `exception.grant`); a lower layer cannot give itself that power. An exception needs a reason. It is an event in the history, the ticket is visibly marked, and the layer whose rule was loosened is notified. Where several layers set the same value, for example Acme two approvals and team A three, an exception needs a grant from every layer whose value is stricter than the new one: going down to two needs team A, going down to one needs team A and Acme.

Granting and using an exception are events of weight, so they carry a fresh signature with the person's SSH key: that is the elevated mode, switched on explicitly, like `sudo`. How long the product keeps the key unlocked (one action, a few minutes) is the product's business. A layer may tighten this, for example by requiring a separate account for exceptions. Agents never grant or use exceptions.

## 5. History and order

### Events

Everything that happens in hone is an **event**: starting a ticket, writing a comment, editing a sentence of a document, completing a step, changing a layer's configuration, granting a right. Events are never changed. A correction, an undo, or a deletion is a later event. The current state of every object is computed from the events.

An event carries:

| Field      | Meaning                                                                                                  |
| ---------- | -------------------------------------------------------------------------------------------------------- |
| `id`       | A UUIDv7 (RFC 9562), created by the writing device. It is the key of the event before and after ordering |
| `scope`    | Where the event belongs (see Scopes)                                                                     |
| `type`     | The event type; its payload has a fixed schema                                                           |
| `account`  | The account responsible: a person or a bot                                                               |
| `agent`    | Optional: the agent that acted for the person (product, model if known)                                  |
| `device`   | The device that wrote and signed it                                                                      |
| `payload`  | The content                                                                                              |
| signatures | The device's signature; for events of weight also the account's SSH signature (Section 4)                |

The time in the UUIDv7 is when the device wrote the event, as the device claims it. The time that counts for rules is the time of the event's position (see Order).

**Event types** are defined by the protocol for every object of this concept: tickets and their fields, relations, and time entries; steps, variants, and exceptions; documents and their edits; comments, questions, and mentions; sessions; changes and reasons; layers, configuration, plugins, accounts, roles, and groups. Types whose names start with `x-` belong to a product or an extension (for example measurements of the code graph). The protocol stores and orders them but does not check their payload, and no rule of the protocol depends on them.

### Order

All events of a tenant have **one order**. Each event gets a **position** in it, and with the position a time that never goes back. Both are assigned in one place: by the server once a team works together, or by a single person's own machine while they work alone. When a server comes later, the whole history moves to it.

Whether an event counts is decided **at its position**: the rules (Section 9) judge it against the history up to the position just before it. Every node judges the same history with the same rules, so every node reaches the same verdict. Nothing is decided by trusting the server's opinion; the server only assigns the order.

An event the rules reject keeps its position and is rejected on every node, with the reason. Nothing is lost: the rejected event stays visible in the history. Every later event is judged at its own position; if it relied on the rejected one, it is usually rejected as well, with its own reason. Submitting again is a person's decision, never hone's.

**Offline.** A device without a connection keeps working: reading, editing text, writing comments and notes. Its events wait for a position. Completing a step offline is prepared and shown as "completed, awaiting confirmation"; it counts only once it has a position and the rules accept it there. If they reject it, it is undone visibly with the reason. Work may go on offline in the next step; the product shows clearly that it builds on a state not yet confirmed.

While one person was offline, another may have sent the step back or completed it. Each statement that a step is done names the step's **round** (Section 8). If that round is already closed at the statement's position, because the step was sent back or is done already, the statement is rejected with that reason ("round closed: sent back by Anna"). The work itself stays: text, code, and comments written meanwhile are not lost; only statements that built on the closed round are rejected, each with its own reason. What to submit again is the person's decision.

Two people editing the same document offline is no special case: their edits are events, merged in the order of their positions. Where both changed the same passage, hone keeps both versions and asks (Section 10).

**Numbers** follow from the order: a rule assigns each new ticket, question, or document the next number of its counter at its position, so the number is unique (Section 3). Submitting a numbered object (Section 3, Drafts) writes a record of its ID and kind into the project's scope, and the number follows from the records before it; so every node counts the same, and the number of a deleted or moved object is never given again. Until then, a draft or an object submitted offline has no number.

### Scopes

Every event belongs to exactly one **scope**, a hierarchical name. A scope decides who may see an event and what a rule may read. The specification fixes the names; their shape is:

| Scope                                                 | Holds                                                      |
| ----------------------------------------------------- | ---------------------------------------------------------- |
| `tenant`                                              | Accounts, devices, project keys, the protocol version      |
| `layer/<layer>`                                       | A layer's configuration, members, groups, roles, plugins   |
| `project/<project>`                                   | The project itself and the records of its numbered objects |
| `project/<project>/ticket/<ticket>`                   | A ticket with its steps, comments, sessions, and changes   |
| `project/<project>/document/<document>`               | A document with its edits, approvals, and comment threads  |
| `project/<project>/question/<question>`               | A question with its answers and its thread                 |
| `project/<project>/page/<page>`                       | A copy of a web page                                       |
| `project/<project>/ticket/<ticket>/session/<session>` | A session of agent work on the ticket                      |

A **rule reads** the scope of the event it judges, the scopes below it, and the project's scope above it, for example the accepted decisions of the project when judging a step of a ticket. It reads another project only where its project names that project to read (Section 7); every other reference across projects is shown, never checked. The configuration a rule applies is written into the ticket's scope as a frozen snapshot (Section 6), so no plugin has to read a layer. Rights are the exception: members, groups, roles, and their assignment always count as they are at the event's position, never frozen, so taking a role away reaches running tickets at once. The core therefore reads the scopes of the layers on the project's path, and every member of a layer may read the scopes of the layers above it; `layer.read` is needed only for layers off one's own path. Every account reads the scope `tenant`, the top layer, and the personal layers: accounts need rights of the top layer, and a ticket's snapshot holds what the personal layer of the person who started it adds.

### Deleting

Nothing is deleted automatically. Deleting is explicit: an account with `scope.delete` deletes a named scope (one ticket, document, question, page, session, or change, or a whole project with its configuration, members, and roles) with a reason. That it was deleted, by whom, when, and why stays in the history; the content is gone. This is how data protection is served ("forget this customer's ticket"). Archiving, that is not loading old data on a device, is the product's business and deletes nothing.

Deleting takes away what later nodes would need to judge earlier events again: an event of a ticket may have relied on a document that is gone. A node that joins after a deletion therefore starts from a **checkpoint**: the state and the verdicts at a position, provided by a node with `checkpoint.provide`, which it checks against the hashes the store keeps of deleted records. From there on, it judges every event itself. For the time before the deletion it trusts the provider: by default the server, with end-to-end encryption a node the tenant runs. The same holds wherever a node cannot read what a verdict depends on: after a layer or a ticket moved to it, and for the events of a project that names another project to read which the node may not read (Section 7). When a history moves to a server, the server becomes a bot account of the tenant with a device of its own and a role that holds only `checkpoint.provide`; it judges every event anyway and signs, on request, the verdicts a node cannot reach itself. This is the same model as es-dcb's snapshots; hone says checkpoint, because a snapshot is the frozen configuration of a ticket (Section 6).

### Nodes and the server

A **node** is anything that runs hone's engine with keys of its own: a person's device, the server, a CI runner, a bot. Every node holds the events of the scopes it may see and judges them itself.

By default the server is trusted: it holds the keys of every scope and can read everything. That makes new and lost devices, search, notifications, connectors, bots, and CI work without extra setup; such services run with the server as nodes of their own. A tenant can tighten this to **end-to-end encryption**, in which the server orders events but reads nothing. Then every service that reads content is a node the tenant runs itself and grants the right to read deliberately.

Working together needs a server. There is no shared folder and no Git branch as a way to exchange events; a single person backs up through an export or the backup of their machine. The server is a Docker container that must be easy to set up.

### What hone needs from below

hone does not define its own store or wire. It needs the following properties from the layer that stores and moves events, and describes them so that any store can provide them:

- one total order per tenant, with a position and a non-decreasing time for every event,
- appending with a condition: "only if nothing matching this query was added since position P",
- a node's own events come back with a position, or with the reason they were refused,
- reading and subscribing from a position, per scope,
- scopes with rights to see and to write, enforced by the store,
- deleting a scope at a position,
- for each rule, reading the scopes listed above,
- refusing a second event with the ID of an earlier one,
- taking over a whole history with its positions and times, when a server comes later,
- fetching content by its hash, such as the files of a package (Section 6), which events name but do not carry, only for a node that may read an event naming it,
- refusing an event that names a package whose files it does not hold, so that no node waits for them forever.

hone's target for this layer is es-dcb, whose wire format becomes the protocol's wire once it is stable. Until then the wire between nodes and the server belongs to the reference implementation and is not normative. The reference implementation reaches its store through a port shaped after es-dcb, with two adapters before es-dcb is ready: the local store of a single person and a simple server that assigns positions in trusted mode.

What es-dcb does not offer yet, and hone has asked for (not normative here):

- a trusted-server mode as the default, with end-to-end encryption as a tightening,
- rules that read declared scopes beyond their own subtree (the project's scope above a ticket, and the projects a project names to read),
- moving the events of a scope to another scope with their verdicts, for moving a ticket (Section 7),
- changing at one position which scopes the nodes below a moved layer read, for moving a layer (Section 4),
- a time for every position,
- moving a log from a single person's machine to a server,
- an engine that deletes the data and keys of a scope once its node loses the right to see it,
- content addressed by hash beside the log, for package files.

## 6. Configuration

### Where it lives

The whole configuration lives in hone: every layer's settings, the project's included, with its packages and plugins. Each change is an event in the layer's scope (Section 5) and an event of weight, so it carries the SSH signature of an account with `layer.configure`. Nothing of it lives in the repository; a CI server that needs it asks hone as a bot with rights of its own.

A layer's configuration holds:

- document kinds with their templates and storage (Section 10),
- ticket fields and ticket statuses (Section 7),
- steps, profiles, selection rules, and the steps required for every ticket (Section 8),
- the plugins filling slots, the language plugins, and the packages adopted (Section 9),
- agent documents (see below),
- additions to the list of events of weight (Section 4),
- for a project, the other projects whose scopes its rules read (Section 7),
- for the top layer, the SSH key types it allows (Section 4),
- the capabilities plugins of the subtree may get (Section 9),
- whether sessions may store the full conversation (Section 13).

The last five are **settings**: like rights, they count as they are at an event's position and are never frozen with a ticket. Everything else is the **process configuration**, which the resolved configuration and a ticket's snapshot hold (see below). Each change writes the layer's whole configuration anew, so a layer removes a definition of its own by leaving it out.

### Packages

A **package** is a building block, not a layer. It holds a manifest (Section 9), configuration definitions, plugins, or any mix of them; there is one package format for all. A package is a tree of files: the manifest `manifest.yaml`, optionally its configuration `config.yaml`, and one `plugins/<name>.wasm` per plugin; it holds no symbolic links. Its hash is the tree hash of these files, defined like the working-copy hash (Section 9), so the same content keeps its hash in any archive. How a package travels (an archive, a link) is the product's business.

A layer **adopts** a package by name, version, and hash. It may change anything in it before the package's content takes effect, and it may leave out parts of it, for example `hone/standard` without the kind test plan; only what the layer then sets binds the layers below. Updating a package is a configuration change of the layer like any other. Events name a package by its hash and do not carry its files; every node fetches them by hash (Section 5). The store gives no position to an event that names a package whose files it lacks, so whoever adopts or approves a package uploads its files first. A layer names a plugin by its package and its name, such as `hone/core/done`; the name means the package as the layer that sets it, or the nearest layer above, adopts it, so a lower layer adopting another version changes nothing set above.

A package may suggest roles; adopting it never defines a role or grants a right. Whoever adopts it defines the roles they want as roles of the layer (Section 4).

A layer may adopt several packages. Each may add entries of its own to the same collection, for example statuses; where two set the same entry, the layer leaves one of them out.

hone defines two packages:

- **`hone/core`** holds the standard plugins of every slot (Section 9): how hone decides when a step is done, what follows it, and so on; and suggests the roles `member` and `account` (Section 4). A slot without a plugin accepts every event, so without it nothing is enforced: every accepted statement completes its step, for example. So that hone's defaults apply from the start, when a tenant is created, its top layer adopts it and defines both roles, in the events that follow the tenant's creation. A layer may replace any of its plugins like any other configuration.
- **`hone/standard`** holds the presets a team works with: the document kinds spec, decision, test plan, module, and research, and steps and profiles that use them. Nothing in it is required, so adopting it changes nothing that is enforced. The product offers it when a tenant is created; adopting it is a choice.

This separates how hone decides from what a team works with.

### Only add and tighten

A lower layer may **add** and **tighten**, nothing else. Whatever a layer above set cannot be removed or changed below, not even a title, a template, or a description. Whoever needs a variant of a step from above defines a step of their own and still keeps any step that is required from above.

**Adding** means a new definition of a lower layer's own: a document kind, a ticket field, a step, a profile, a role, a check on a step, a selection rule, a plugin for a slot that no layer above fills.

**Tightening** means changing a value from above in the one direction the protocol names for it:

| Value                               | Tighter direction   |
| ----------------------------------- | ------------------- |
| A step in a profile, a ticket field | optional → required |
| Number of approvals a step needs    | higher              |
| Template of a document kind         | loose → strict      |
| Skipping a step                     | allowed → forbidden |
| Reason for skipping or rejecting    | optional → required |
| Agent may complete a step alone     | yes → no            |
| Rights of a role                    | fewer               |
| Capabilities a plugin may get       | fewer               |
| Events of weight                    | more                |

A plugin's parameters are fixed from above unless the plugin's manifest names a direction for a parameter ("higher is stricter"); then a lower layer may change it in that direction only. A lower layer states only the parameters it changes; the defaults of the manifest are written out where a layer first fills the plugin's place. Every other value set above is fixed, because hone cannot know which direction is stricter. The specification marks every value of the table in the schema of the configuration with its direction, in the same words a manifest uses, so one check of the core covers all of them.

The core checks this rule at the position of every configuration event and rejects an event that loosens anything set above. A layer may change and remove its own definitions freely; that affects only new tickets. When a layer above later tightens a value that a layer below had set looser, the stricter value counts and hone shows the conflict. A layer removes only what it set itself, so there is no removal marker such as `null`.

**Required for every ticket.** A layer may name steps that every ticket of its subtree must have, whatever its profile ("always a review"). Every profile, from above or below, contains them. Lower layers add profiles and selection rules freely. Selection rules from above are tried first; a rule below decides only for tickets that no rule above matched. So a team builds its own workflows, and what the company requires is part of each of them.

### The resolved configuration

The rules never read layers. They read the **resolved configuration**: one document of pure data with everything needed to judge a ticket and nothing that runs code. It keeps the properties of the previous design:

- **Canonical** (RFC 8785), so its hash is a stable identity of the content.
- **Self-contained**: schemas of document kinds are embedded and plugins are named by the hash of their package, so a snapshot needs no package's configuration, only the files of the packages it names, fetched by hash.
- **Explicit**: every default is written out, so whoever reads it needs to know no defaults.
- The origin of every definition (which layer or package) lives beside it, never inside it, so the hash depends only on the content. Where a lower layer tightened a value, the origin also keeps the looser values above it, because an exception needs a grant from each layer it loosens past (Section 4).

It is built from top to bottom: the layers from the tenant down to the project, then the personal layer of the account that starts the ticket, then the ticket's own additions. A personal layer applies in every project, so it may not fit one, for example a step of it that requires a step the project does not have. Where only the personal layer makes resolving fail, the ticket is resolved without it and hone shows the conflict; the person can still start tickets there. Definitions are maps keyed by name, so layers combine key by key; the notation for editing is the strict YAML profile of Section 10.

### Frozen per ticket

When a ticket starts, its resolved configuration is written into the ticket's scope as a **snapshot** event. The rules of the ticket read only this snapshot, so a ticket keeps the rules it started with, and no plugin has to read a layer above the project. Rights and settings are not part of the snapshot (Section 5). Plugins are frozen with it: the snapshot names every plugin by hash, so a ticket keeps the plugin versions it started with as well.

The snapshot is an event of its own beside the ticket's creation, and every node checks it: it must equal the resolved configuration at its position. A ticket started offline while a layer above changed its configuration therefore exists, but its snapshot is rejected. Until a snapshot counts, the ticket has no configuration: statements that need rules, such as completing a step, are rejected, while text, comments, and questions written meanwhile stay. The person confirms the current configuration with a new snapshot, as with a closed round (Section 5).

A change above reaches a running ticket only when an account with `ticket.update-configuration` switches it; the switch writes a new snapshot, the same kind of event, and is visible in the history.

Documents have no snapshot, because they belong to the project and not to a ticket. Their events are judged by the project's resolved configuration at the event's position; "only add and tighten" already keeps existing documents valid.

**Additions to a single ticket.** An account with `ticket.extend` may add steps, checks, or required fields to one running ticket at any time. The addition is an event, becomes part of the ticket's configuration on top of its snapshot, and only adds or tightens, never removes or loosens. Loosening for one ticket is an exception (Section 4). When the ticket switches to a new snapshot, its additions apply again on top of it, while its exceptions lapse visibly, because they loosened values of the old snapshot; they are granted again where still needed.

### Agent documents

Agent documents (instructions such as `AGENTS.md`, skills, agent profiles) are layered by **appending**: a lower layer adds sections and skills of its own, never changes or removes those from above, and never replaces a skill from above by one of the same name. The agent receives everything joined from top to bottom, each part with its origin ("from Acme", "from team A"). Limit: hone cannot check whether an appended text contradicts one from above; only a review of the document, or a layer that forbids changes to agent documents below it, catches that. How the product hands the joined documents to a concrete agent is the product's business.

### Generators

A **generator** is a plugin that produces events of a layer from an outside source, for example the choices of a ticket field from a service catalog, or groups from an identity provider. One node runs it and the result is written as ordinary events: a configuration change, groups, or roles, signed by an account that holds the rights for them. For the protocol these are events like any other; nothing records that a generator produced them. A generator never runs during a check, so it may do things that vary over time, such as reading the network, if its capabilities allow it (Section 9).

## 7. Tickets

hone has a complete ticket system of its own. Tickets live only in hone, in their project's scope (Section 5), never in the repository.

### Identity and number

Like every object, a ticket has an **ID** (Section 3): a UUIDv7, the internal key that references store and that never changes. People never need to read or type it. People use the ticket's **number**: tickets are counted per project (`#42`), and across projects the project's key comes first (`webshop#42`). A ticket begins as a draft and gets its number when it is submitted (Section 3); until then, and until a ticket submitted offline has its position, it shows as "draft" or "new, no number yet".

### Fields

A ticket has these fields:

| Field       | Meaning                                                                                                                 |
| ----------- | ----------------------------------------------------------------------------------------------------------------------- |
| title       | One line                                                                                                                |
| description | Markdown, edited live together like a document in hone (Section 10)                                                     |
| status      | One of the statuses the layers configure (see Status)                                                                   |
| priority    | One value of an ordered list the layers configure, for example low, normal, high, critical. Lower layers may add values |
| responsible | Optional: the accounts responsible for the ticket as a whole. Who works on a step is set on the step (Section 8)        |
| due         | Optional: a date                                                                                                        |
| estimate    | Optional: minutes                                                                                                       |
| profile     | The workflow the ticket follows (Section 8)                                                                             |
| external    | References to tickets in other systems, each with system, key, and URL; one hone ticket may refer to several            |

**Custom fields** are defined by layers. Each has a type: text, number, yes/no, date, account, ticket, document, URL, single choice, multiple choice. A layer may make a field required and says from when: when the ticket is submitted (the default) or before a named step completes. A lower layer may add fields, make a field required, or move the point from which it is required earlier, never remove a field from above or move the point later.

The fields are what profile selection reads (Section 8): there are no separate attributes.

### Status

The status is a free field. hone does not derive it from the steps: a ticket in status "done" with open steps is possible and accepted. Whoever wants the status set automatically lets a bot write it (Section 9).

Layers configure the statuses. Each status has a **rank**, an integer used only for sorting, for example 10 "open", 20 "in progress", 30 "in QA", 40 "live", 40 "dropped". Ranks may repeat, for statuses that are distinct but equally far along, and gaps let a lower layer add a status between two from above. Nothing in the protocol asks whether a ticket is finished; filters such as "open tickets" are the product's, and a plugin that needs to know takes the finished statuses as a parameter.

### Relations

Relations between tickets use the link mechanism of documents (Section 10): only the forward direction is stored, the reverse ("blocked by", "child of") is computed. Ready types are `parent`, `blocks`, `duplicates`, and `relates`; custom types live in the namespace `x-<name>`. A relation is data: whether `blocks` prevents anything is a check that a layer switches on, with the statuses at which a blocking ticket no longer blocks.

**Across projects.** Any object may refer to an object of another project of the same tenant, never across tenants. `parent` may point into another project, so a feature ticket in one project can have its parts in others (for example `app#17` and `webshop#42` as children of `product#5`). A link stores only the target's ID, so it stays valid when the target moves; whoever may not read the target sees only that a linked object exists that they may not read, no key and no title. The reverse reference is shown only to those who may read the source. References across projects are shown, never checked, except into the projects a project names to read (see below).

**Reading other projects.** A project may name other projects of the tenant whose scopes its rules read, read-only, for example a project for security work that reads the projects whose code it fixes. Its checks then see those projects' binding decisions and modules, and nothing flows back. Naming is not transitive: a project that a named project names in turn is not read. A node that cannot read a named project cannot judge the naming project's events and takes their verdicts from a checkpoint (Section 5), so every member of the naming project should hold `project.read` on each named one; hone shows members who lack it.

### Moving a ticket

An account with `ticket.move` on its project and `ticket.create` on the target moves a ticket to another project of the tenant, with a reason. Moving writes two events, because no node needs to read both projects: one in the old project, which says where the ticket goes, and one in the target, which receives it and is the record of its new number. Once both count, the store moves the events of the ticket, with its steps, comments, sessions, changes, and the questions that arose in it, to the target, unchanged and with their verdicts, and removes them at the old place (Section 5). The signatures stay valid, because the events are not rewritten. A node of the target that cannot read the old project cannot judge those events again and takes their verdicts from the store, as from a checkpoint; where the target names the old project to read, its nodes check that the ticket was sent before they accept it. If only one of the two events counts, the ticket stays visibly incomplete on that side ("move incomplete" or "arrival without ticket"); hone never repairs it silently. In the target the ticket keeps its ID and its frozen configuration (Section 6) and gets a new number; its questions get new numbers too. The old numbers are never given again: they show where the ticket went to whoever may read the target, and "moved" to anyone else. Documents belong to the project, not to the ticket, and stay.

### Time

A ticket has an optional estimate and **time entries**: each says who, when, how long, and optionally for which step. The sum per ticket or step is computed, never stored.

### Observed context

Which code a ticket touches follows from its recorded changes (Section 14). Which code it _will_ touch is research: an analysis or a person records observed modules or code locations, each with its source and whether a person confirmed it. This list is context, not input; modules change only through documents (Section 10).

### Other ticket systems

Connectors to Jira, GitHub, and other systems are product. They sync whatever the other system can represent; by default only comments and status go out, steps, notes, and sessions stay in hone. Which fields a connector syncs is defined by the connector. The protocol keeps only the references in `external`.

## 8. Steps, profiles, and workflows

### Step

A **step** is a reusable building block of work, defined once in a layer and used in many profiles:

```yaml
# a step definition; the key is its name
review:
  title: Review
  works: [developer] # roles that work in the step
  inputs: [spec, decision] # document kinds it reads; `ticket` stands for the ticket
  outputs: [] # document kinds it produces
  requires: [] # further steps that must come first
  checks:
    before-start: {} # checks a step must pass to start, by label
    before-complete: # checks it must pass to complete, by label
      approved:
        { plugin: hone/core/approvals, params: { role: architect, min: 2 } }
  outcomes: # only deviations from the normal order, see Order
    changes-requested: { next: implementation }
  done: {} # parameters of the done rule (Section 9)
  skip: { allowed: true, reason: optional }
  reject: { reason: required } # choosing one variant rejects the others
  agent-completes: false # may an agent complete it alone
```

A step names roles, never persons. It contains no instructions for a specific agent; those are agent documents (Section 6).

### Profile and selection

A **profile** is the workflow for a kind of ticket: which steps it has and whether each is required or optional. Steps are a map, so layers combine them key by key, and every profile contains the steps a layer requires for every ticket (Section 6). A required step holds up the steps after it until it is done or skipped; an optional step holds up nothing, and may still be worked on.

**Selection rules** choose the profile from the ticket's fields: a rule compares fields with values (a value for equality, a list for membership), every compared field must match, and the first matching rule wins. A rule that compares nothing matches every ticket, so a layer sets its default as a last rule, and a layer below still adds rules for the tickets no rule above matched. Rules from above are tried first (Section 6). A ticket that no rule matches has no profile, only the steps required for every ticket. There is no expression language; whoever needs more lets a plugin decide (see Logic as plugins).

The profile is chosen when the ticket is submitted: the submission names it, and the rule of selection checks it. A draft has no profile and no steps. Changing fields later does not change the profile.

A ticket can **switch its profile** midway, with `ticket.switch-profile`, recorded in the history. Steps present in both profiles keep their state. Completed steps of the old profile stay visible in the history but no longer count. Changing a profile's definition affects only new tickets; a running ticket keeps its frozen version (Section 6).

### Order

The normal order follows from inputs, outputs, and `requires`: a step comes after the steps whose outputs it reads and after those it requires. Adding a step means inserting a node, not rewriting a list. Cycles are an error.

**Outcomes** are only for deviations. A step completes with an outcome; without one it is `done`, and `done` follows the normal order. A step names further outcomes and what follows each:

- going back: review `changes-requested` → implementation,
- a fallback: deploy `failed` → rollback,
- a branch: triage `not-a-bug` → close.

Going back opens the target step again as a new round (see When a step is done); its earlier completion stays in the history. The steps between it and the step that sent it back are open again too.

A step **starts** explicitly: someone who works on it begins it, and the start opens a new round. Whether it may start is judged at the start (the slots `next` and `before-start`, Section 9), so a condition met later, such as a fact or a blocking ticket that closed, lets the step start then.

**Parallel** means several steps open at once: steps that the order does not separate run side by side. A step after several parallel steps waits for all of them by default; a check before start may say otherwise.

### When a step is done

Each step has accounts that work on it: assigned to the step in a ticket, or, with nobody assigned, anyone with one of its roles. An assigned account must still hold one of the step's roles; assigning narrows, never widens. An account with one of the step's roles may assign itself. Each account that works on the step states that it is done, an event that needs `step.complete`, names the step's round, and may name an outcome. Whether the step is done is decided by its **done rule** from these statements, for example "2 of 3 say done". The default: every account assigned to the step says done; with nobody assigned, one account with one of the step's roles. The done rule decides at each statement whether that statement completes the step, and with which outcome; the decision is part of the statement's verdict (Section 9), so two statements written offline complete the step once both have their positions, without a further event. The statement that makes the step done must pass the checks before completion. The done rule's parameters set at its slot apply to every step; a step's `done` only tightens them, for example `min: 2` for a review.

Every time a step opens, a new **round** begins: the first time, and again each time it is sent back. Statements count only for the round they name, so a statement for a closed round is rejected (Section 5).

Whether an **agent** may complete a step alone is set per step. The default is no: a person confirms.

Completing a step does not lock anything. The step watches its documents; it does not freeze them. Its completion was valid at its position and stays valid. If a document it approved changes later, the approval no longer matches the content (Section 11), or a change of the step is recorded later (Section 14), hone shows the step as "changed since completion", computed, never stored. A layer may tighten this through the done rule's parameters: the step then counts as done only while its approvals match the current content, and otherwise holds up the steps after it until someone approves again.

### Skipping

By default every step can be skipped, with an optional reason, recorded in the history (`step.skip`). A layer may forbid skipping a step or require a reason.

### Variants

A step can hold several **variants** side by side: of code, documents, or diagrams. Two people writing a new document in the same step are two variants. When someone starts what another already writes in the same step, hone asks "join or own variant?".

In the end one variant is chosen by an account with `variant.approve`, which approves it; a check of the step may require approvals of its documents first (Section 11). A step with two or more variants not rejected completes only once one is chosen. Choosing one variant rejects every other, with one reason for all and optionally a reason per variant; a step without variants needs no choice. Parts of rejected variants can be taken over, with their origin recorded. Rejected variants stay as "rejected, because …" and become project knowledge; by default rejecting needs a reason. A code variant is a set of recorded changes (Section 14); how the product keeps it on disk (a worktree, a branch) is the product's business.

### Work outside hone and facts

Much work happens outside hone, for example designing interfaces in the IDE. The step is the frame in hone: start, context, questions, checks, end. The product opens the IDE at the right state, hands the step's context to the local agent, and shows the working state while the step runs.

Rules need facts from the machine, such as "the work is committed" or "the branch is `feat/42`". Such **facts** are part of the result of a check over the working copy (Section 9): a plugin defines which facts exist (for example a plugin for Git, in a package of its own, since Git is the product's business), a node determines them and records them. The protocol knows only the form: fact, value, from which node, for which state. Whether a step may complete only once the work is committed is a check a layer switches on, with a parameter of the fact plugin that turns an unwanted value into a finding.

### Logic as plugins

Everything in this section that decides something is the standard plugin of a slot (Section 9): what may start (waiting for preceding steps), the done rule, interpreting outcomes and the order, the variant rules, selecting the profile. A layer may replace any of them, for example with step logic such as "more than 3 modules touched: add an architecture review". Such a plugin is a rule over the history and therefore deterministic.

## 9. Plugins and slots

### One mechanism

All logic beyond the fixed core comes from **WebAssembly plugins**. Built-in behaviour is no exception: hone's defaults are standard plugins in the package `hone/core` (Section 6), built the way anyone would build a plugin, so a layer can replace each of them. Other implementations run the same `.wasm` files, so "the same history gives the same verdict" holds by construction, not by reimplementing.

WebAssembly, because a plugin runs isolated from its host and can do only what it is handed; because plugins can be written in any language that compiles to it; and because a call is simple: JSON in, JSON out.

### Slots

Every decision hone makes about the process is a **slot**: the protocol defines its entry point, its input, and its output, and a layer fills it with a plugin. The slots:

| Slot              | Decides                                                                                                      | Kind |
| ----------------- | ------------------------------------------------------------------------------------------------------------ | ---- |
| `before-start`    | Whether a recorded result of a check counts at a start (default: every result counts)                        | rule |
| `before-complete` | Whether a recorded result of a check counts (default: every result counts)                                   | rule |
| `done`            | When a step is done (default: every assigned account says done)                                              | rule |
| `next`            | Whether a step may start: the order, outcomes, step logic (default: wait for the preceding steps, Section 8) | rule |
| `select`          | Which profile a ticket gets (default: the selection rules)                                                   | rule |
| `variants`        | How a variant is chosen and whether rejecting needs a reason                                                 | rule |
| `template`        | Whether a document fulfils its kind's template (Section 10)                                                  | rule |
| `fields`          | Whether a ticket's fields are valid and required fields are set                                              | rule |
| `change`          | Whether a recorded change is accepted, for example whether it needs a written reason (Section 14)            | rule |

Besides the slots, a step names **checks** by label, before it starts and before it completes: each is a rule plugin that judges the event itself, or a check over the working copy (tests, compiling, architecture rules, anchors, public API, facts such as "committed"), whose recorded result the slot `before-start` or `before-complete` judges. A check may compare the working copy with a second one, its **base** (for example the state the step started from), which the caller chooses and the recorded result names; so a check can tell whether a public API changed. **Language plugins** serve the symbols and public API of the files of a language to checks; a layer names them by language, and two plugins for one file extension conflict.

**The fixed core has no slot:** data formats and the history, the order, the plugin host with hash pinning and capabilities, rights and exceptions, and the rule "only add and tighten". Replacing any of them would let a plugin decide who may replace plugins.

Automation that writes events, for example setting the ticket status when the last step completes, is not a slot. It is a bot (Section 4) with rights of its own, so its actions are visible and limited like anyone's.

### Two kinds of plugins

**Rules** judge the history. Every node runs them at the position of the event they judge and must reach the same verdict, so they are deterministic, and the host enforces it:

- A rule gets the event it judges, the ticket's snapshot (Section 6), and its parameters. It reads further history itself through a read-only **query** function of the host: events by type and scope, up to the position just before the judged event, only in the scopes a rule may read (Section 5). The protocol defines the query and the event types; each plugin computes what it needs from them. So the logic lives in the `.wasm`, and no implementation has to rebuild it.
- It gets no network, no files, no environment. The query returns only accepted events, with their results; a scope the rule may not read returns an error to the plugin.
- Its clock is the time of the judged event's position, and its random numbers come from a seed fixed by that event. Determinism is enforced, not only required.
- It is limited by **fuel**, the number of instructions it may execute, and by memory, both set in its manifest. The protocol defines how fuel is counted, instruction by instruction, so every runtime counts the same. A time limit would not do: a slow device would hit it where the server does not, and the nodes would disagree. A plugin that runs out of fuel, traps, or returns invalid output fails the same way everywhere; the event it judged is rejected with the reason `plugin-failed`.
- It returns a verdict: accepted, or rejected with findings (code, message, and optionally the object concerned). Findings have no levels: every finding rejects. Where a slot decides more than acceptance, an accepted verdict also carries the slot's **result**, for example the done rule's decision that a statement completes a step with an outcome. The result is part of the verdict: every node computes the same, a reader takes it as given, and a checkpoint carries it.

**Checks** look at a working copy: they read source files, compile, run tests. Not every node can do that, and the result depends on the machine. So one node runs a check, and the result is recorded as an event in the project's scope, so one run serves every ticket: the plugin (by its package's hash), its parameters, the **working-copy hash**, the findings, and the facts it found; the node is the event's own. Recording a result needs `check.record`. Every finding fails a check.

- The working-copy hash is defined by the protocol: one line per file, the SHA-256 of the file and its path as `sha256sum` writes them, sorted by path, and the SHA-256 of that text. A symbolic link counts as a file whose content is its target; the executable bit does not count. Which files belong to the working copy (ignored files, generated files) is the product's business.
- No node runs a check again. A rule decides whether a recorded result counts: it compares the result's working-copy hash with the one the starting or completing event names, and looks at who recorded it. By default every result without findings counts; a layer may tighten that, for example "only results from the CI bot".
- A check gets the real clock and real random numbers and is limited by time.
- A check may run **commands** (for example `cargo test`). They are declared in the manifest with fixed arguments; the host runs them and hands their output to the plugin, which turns it into findings. A plugin never starts a command itself.

**Language plugins** are checks that know the symbols and the public API of one or more languages. Other checks reach them through the host, because one WebAssembly plugin cannot call another. One language plugin per language serves checks and, in the product, the code graph. The structured form of a public API (symbol, kind, parameters, how each is passed, return type, and so on, plus line and text) stays as in the previous design: the plugin emits everything, the host compares a language-neutral projection.

### Capabilities

A plugin can do nothing beyond what hone hands it. Anything more is a **capability**, requested in the manifest with a plain-text reason: hosts it may reach, paths outside the project it may read, commands with their arguments, environment variables, memory, and fuel or time. Rules can request only memory and fuel.

An account with `plugin.approve` approves a package with its capabilities, in a layer's scope, for that layer and everything below; the approval names the package's hash, which covers the manifest and every `.wasm`, and is an event of weight. A changed `.wasm` or a changed request needs a new approval. Only packages with plugins need one; a package of configuration only runs no code. A layer can forbid capabilities for everything below it, for example "no plugin may reach the network" (Section 6: fewer capabilities is tighter). The limits are a setting: they count at an event's position, so a recorded result of a plugin that a layer forbids later no longer counts.

### Packages and manifest

Plugins come in packages (Section 6), shared as one file (an archive) or a link; a catalog may come later. A package has a readable **manifest**, the only description of its plugins. It holds only what cannot be derived:

- name with namespace (`acme/payments`), version, protocol version, description, authors, license, an optional link to the source,
- dependencies on other packages, with versions: adopting a package needs each dependency adopted by the same layer or one above, in a compatible version,
- per plugin: its requested capabilities, each with a reason; the parameters it accepts, as a JSON Schema, and for each parameter optionally the direction that is stricter (Section 6); for a rule its fuel and memory, both required; for a language plugin its file extensions.

Every node evaluates the JSON Schemas of a configuration, the parameters of plugins and the fields of document kinds, so they follow a strict profile in which every implementation reaches the same result: references only within the same schema and never in a circle that reads nothing further into the value, formats asserted only for dates and times as hone defines them, and regular expressions only in the interoperable subset I-Regexp (RFC 9485). A schema outside the profile makes the package or the configuration invalid.

hone derives the rest and shows it on installation, never storing it in the manifest: which files the package adds, its entry points and thereby the kind of each plugin, the hashes, and which kinds of access the `.wasm` imports. Imports beyond the requested capabilities are a warning. hone refuses a package whose files do not match its manifest. A package may suggest roles; it never grants rights to anyone.

### Runtime

A plugin is a WASI preview 1 module. Only the contract is normative: entry points, JSON in and out, the query function, capabilities, fuel, and the binding that passes JSON between host and module, which is the plug-in ABI of Extism, so its PDKs serve every language; another runtime provides the functions of its kernel. A generator (Section 6) has an entry point of its own: it gets its parameters and the layer's configuration and returns drafts of events, which an account signs. hone's host uses Extism on wasmtime; the runtime manifest it builds from the approved capabilities is not part of the protocol. The WebAssembly component model may follow as a second binding.

## 10. Documents

### Document kinds

Every document has a **document kind**, defined by a layer: its label for numbers (`ADR`, `Spec`), its lifecycle and statuses, its template, its schema for structured fields, and where its documents are stored. The protocol knows no design concept, only the mechanisms below. The kinds spec, decision, test plan, module, and research are presets in `hone/standard` (Section 6); a team may change, replace, or ignore them and define kinds of its own, such as a threat model.

A document belongs to its project, not to a ticket. That it was created in `#42` follows from the history (creating it is an event in `#42`); that it was used in `#57` and `#80` follows from those tickets' references. hone shows both; neither is stored twice.

### Storage

Each document kind sets where its documents are stored, **either in hone or in the repository, never both**. The default is hone, for every kind, the presets included.

- **In hone**, a document lives in its project's scope (Section 5). It is edited live together, and every edit is an event. Outside hone it is readable through hone or an export.
- **In the repository**, a document is a file and is treated like code: it is edited within a step, and its edits are recorded as changes (Section 14). This suits documents that move with the code, such as API descriptions. The file holds only the document's ID in its front matter and its content: the body and the fields of its kind. Its status, links, approvals, and number are in hone, so rules read them like those of any other document. Read without hone, the file shows its content, but no status, links, or approvals. hone learns the content of the file from a node that reads it from a working copy and records it as an event; the content hash, approvals, and sources refer to the latest content recorded.

When a kind changes its storage, hone moves its documents once: a node writes the files or reads them in, and the move is an event that names each document's content hash. Approvals stay valid, because the content hash does not depend on where a document is stored.

### Format and content hash

**The data model is JSON; the notation for text is a strict YAML profile.** A document is fields (the front matter, in Markdown documents) and a Markdown body. One data model serves documents, events, configuration, and plugin input and output, and JSON Schema checks all of them.

The strict profile exists because YAML parsers read the same text differently: a YAML 1.1 parser turns `NO` into `false`, `010` into 8, and `2026-11-16` into a date. The profile allows only the subset everyone reads the same: no floating-point numbers, no anchors, aliases, tags, or duplicate keys, ambiguous strings quoted, dates as strings.

The **content hash** identifies a document's content, wherever it is stored. It is the SHA-256 of the canonical JSON (RFC 8785) of the fields and the normalized body (NFC, LF, no trailing whitespace, no leading or trailing blank lines). Reformatting, CRLF, and trailing whitespace leave it unchanged; every change to a field or the text changes it. Hashing a Markdown syntax tree is excluded, because two parsers would hash differently.

### Lifecycle and status

A document begins as a draft (Section 3): readable in its project, without a number, and not approvable. Submitting it gives it its number; from then on its kind's lifecycle applies. A kind has one of two lifecycles:

- **`decided`**: the document has a status from its kind's statuses and can be approved. Examples: spec, decision, test plan.
- **`living`**: a definition that evolves with the code and is never binding. Example: module. It may have statuses that are never binding, such as `active` and `retired`, so a module that the code no longer has is retired, not deleted.

Statuses are configurable per kind. The protocol knows one property of a status: whether it is **binding**. Every `decided` kind has at least one binding status. Setting a binding status needs `document.approve`. `hone/standard` uses `proposed`, `accepted` (binding), `rejected`, and `deprecated`.

A document that once had a binding status is **never edited again**, even after a later status that is not binding. A change is a new document that replaces it through the link `supersedes` ("superseded by ADR 12"); the old one is not touched. "Superseded" is never stored: it is computed from the links, so the old document's hash and approvals stay valid, and "what applied when" follows by itself. A superseding document counts when its own status is binding.

Only binding documents bind agents and checks. A check such as "changed code needs a binding decision" is therefore a plain check of the state.

### Templates

Every kind has a **template** with fields and sections. A template is either:

- **loose**: it only fills the start of a new document, or
- **strict**: the sections must exist and be filled; the `template` slot checks it (Section 9). It is a rule in both cases; for documents in the repository it judges the latest content recorded from the file.

A lower layer may make a loose template strict, never the reverse.

### Links and anchors

A document stores only **forward links**; the reverse ("superseded by", "verified by") is computed. Links store IDs. The link types:

| Link                             | Target                                                               |
| -------------------------------- | -------------------------------------------------------------------- |
| `supersedes`                     | Documents this one replaces                                          |
| `affects`                        | Anchored documents (for example modules) this one deliberately binds |
| `verifies`                       | Documents whose criteria this one checks                             |
| `depends-on`                     | Objects this one depends on                                          |
| `relates`                        | Any related object                                                   |
| `code`                           | Code as `path#symbol`, with several repositories `repo:path#symbol`  |
| `parent`, `blocks`, `duplicates` | Ticket relations (Section 7)                                         |

Custom link types live in the namespace `x-<name>`. A link may point to any object of the same project or of another project of the tenant; links into another project are shown, never checked, except into the projects a project names to read (Section 7).

**Anchors** locate code: a path, a glob, or a symbol. Any kind may have anchors; a language plugin resolves symbols (Section 9). Which repository location belongs to a repository name is bound on the device (product).

### Modules (preset)

A **module** is a named boundary in Ousterhout's sense: an interface behind which something is hidden, its secrets. Specs and decisions describe what is built; modules describe how it is cut. A module can be a function, a class, a file, a package, a subsystem, or a service; its anchors say where it lives. The module document holds its name, interface, secrets, anchors, and parent module, so modules form a tree. Its lifecycle is `living`: anchors move during refactoring. Only explicitly defined modules are tracked. A deliberate cut or a shifted boundary is a decision that `affects` the module.

### Editing together

Documents in hone are edited **live**: every edit is an event that names the state it was made on and the passage it replaces. Edits apply in the order of their positions (Section 5), so every node reaches the same text. When the passage an edit replaces was changed since the state it names, the edits conflict: the later edit is rejected and stays visible in the history with its text, so hone keeps both versions and a person decides with a new edit. Two people typing in the same paragraph collide only when they change the same passage. Offline edits are no special case: they get their positions on reconnect and merge the same way.

**Overlapping work.** When several tickets work on the same document or the same code, which follows from recorded changes (Section 14) and the working state of running steps, hone warns. It does not block unless a layer switches on a check that does. Contradictions in content are for the review to catch.

## 11. Approvals, comments, questions, and mentions

### Approvals

An **approval** is an event that names a document, its content hash at the moment of approving, and the decision: `approved` or `changes-requested`. It needs `document.approve` and carries the SSH signature of the approving account (Section 4). A variant is approved by choosing it (Section 8).

Code is approved by its **working-copy hash** (Section 9): an account with `code.approve` approves the code of a working copy or requests changes, in the ticket. The check `hone/core/approvals` can count these approvals for the working copy that a completing event names, so new code needs new approvals.

- An approval binds to the **content hash**. If the document changes afterwards, the approval no longer matches its content. It stays in the history; it no longer counts.
- Who must approve, and how many, is a check of the step (`hone/core/approvals`, Section 8), separate from the done rule, which counts who says done. Each account counts once, however many approvals it gave, so one account cannot fill a quorum alone; its last decision counts.
- Approvals live only in hone, also for documents in the repository (Section 10).

A summary of a review, drafted by an AI from its threads, is a view of the product, not data of the protocol.

### Comment threads

Review consists mostly of questions, objections, and answers, and that is often where the why behind a decision lives. Comment threads are therefore part of the protocol, as data, not as a user interface.

A thread is **anchored to any object**: a ticket, a step, a question, a document, a passage of a document (with the content hash and a quote to find it again), code (by content, as a change is anchored, Section 14), a change, a session. A thread belongs to its object. When the content it is anchored to changes, the thread becomes **outdated**; it stays visible and must still be resolved explicitly.

A thread is opened, answered, resolved, and reopened, each an event; its state is computed. It has a free kind (`hone/standard` suggests question, concern, suggestion, note) and may be **blocking**. Anyone with `comment.write` may resolve or reopen a thread. Resolving without a message does not answer it, because a silent "done" documents no why.

### Mentions

Any text (a comment, a description, a document, an answer) may **mention** any object, as `@anna` mentions a person: a ticket, a document, a question, a step, a change. The text stores the object's ID. The mentioned object shows where it is mentioned; that is computed, never stored. How a person types a mention is the product's business.

### Questions

A **question** is an object of its own, separate from comment threads, because it has an owner and consequences. It carries:

| Field      | Meaning                                                                                  |
| ---------- | ---------------------------------------------------------------------------------------- |
| text       | The question                                                                             |
| ticket     | Optional: the ticket it arose in; a question of the project-wide list has none           |
| step       | Optional: the step it arose in                                                           |
| asked by   | The account (and agent) that asked it                                                    |
| holder     | Who must answer: an account, a role, or the project-wide list                            |
| priority   | A value of the priority list; taken from the ticket by default, changeable by the holder |
| assumption | What work assumes until the answer comes                                                 |

Questions are numbered per project (`Q 7`, Section 3).

**Moving.** A question an agent asks goes to the person using the agent as a draft (Section 3); the person submits it, with which it gets its number, or discards it. The answer goes into the shared context. Only a person moves a question on, with `question.move`: to an account, a role (for example the product owner), or the project-wide list. The agent may suggest a target ("suggested: product owner"); the person confirms it with one action or picks another. Neither an agent nor a workflow moves a question by itself, so the person who moves it has first judged whether it is needed and correctly put.

**While a question is open**, work continues with its assumption, visibly marked, unless the workflow says otherwise. When the answer comes, whoever answers marks whether it **differs from the assumption**; hone cannot judge that from text. If it differs, the question's step counts as open again (computed, no new event) until someone completes it again. A layer weakens that by replacing the standard plugin that decides the order (Section 8), because a parameter can only tighten.

A comment can be turned into a question with one action; the question keeps a reference to the comment. A question is discussed in a thread anchored to it.

## 12. Knowledge and sources

Knowledge belongs to the project. Documents live at project level, and a ticket refers to the documents created or used in it (Section 10).

A **source** is a reference with a fixed state, so whoever reads it later sees what was relied on, not what is there now:

| Source               | Fixed by                                          |
| -------------------- | ------------------------------------------------- |
| a document           | its content hash                                  |
| code                 | its content, as a change is anchored (Section 14) |
| a comment            | the comment's event                               |
| an answered question | the answer's event                                |
| a ticket             | the position at which it was cited                |
| a web page           | a copy of it (see below)                          |
| a session            | the parts shared before it was cited (Section 13) |

Documents, changes, reasons, answers, and sessions list their sources. A source of a document or a web page may mark the passage that was relied on, by quoting it. A document's sources are part of its content, so an approval covers them. A source in a project the reader may not read is shown, never checked.

**Copies of web pages.** For a URL, hone keeps a plain-text copy of the page as it was when used, with the date. The copy is made by the machine that cites it, so hone keeps exactly what that agent or person saw. The server never fetches anything. A copy is an object of the project, a **page**: it can be cited again, each time with the passage relied on then, and deleted on its own, for example when it holds personal data.

**Web research** is a normal project document with all its sources, of the kind research in `hone/standard`. That an agent summarized it follows from who wrote it. A layer can require sources, for example "research documents need at least one source", with a standard check.

## 13. Agents

No agent runs in hone or on the server. Every person connects their own local agent, Claude Code or any other. The product connects it (over MCP or ACP); the protocol defines what agents leave in a project.

**Acting on behalf.** An agent always acts for the person using it, writes only through the same events and rules as that person, and may at most do what that person may (Section 4). The history shows both ("Claude Code for Ben"). Whether an agent may complete a step alone is set per step (Section 8). Agents never grant or use exceptions.

**Sessions.** The shared context of agent work is a **session**, and it belongs to a ticket and optionally to a step. It has a scope of its own below the ticket's, so it moves with the ticket and can be deleted on its own, for example when a message held personal data. A session holds:

- the agent (product and, if known, model) and the person it worked for,
- decisions made, open questions (Section 11), touched files, and sources (Section 12),
- by default the full conversation.

A session stays on the person's device until the person hands it over, ends it, or shares it explicitly; the product shares it at the latest when the step completes. Before that, the person may remove single messages: only the note that messages were removed is shared, never their content. So a password pasted by mistake never leaves the device. The price: a session not yet shared is lost with its device. Each sharing adds a part with what is new since the last one; only the session's person adds parts. Because a session reaches hone only when it is shared, a reference to a session that is not found is shown, never checked.

Anyone with `session.write` on the ticket can continue a shared session with their own agent; continuing starts a new session that names the one it continues, so every session has one person. A layer may forbid storing the full conversation; then only decisions, open questions, touched files, and sources are kept. This is a setting: it counts from its position on, also for running tickets.

The full conversation is stored in the agent product's own format, marked with product and format, so the same product can resume it. A shared format across agent products is an open question (Section 16).

**Agent documents** (instructions, skills, agent profiles) are configuration, layered by appending (Section 6). A skill is a text with further files of text; an instruction and an agent profile are a text.

**Questions** of an agent go to its person; only a person moves them on (Section 11).

Automation without a person, such as an automatic review step, is a bot with rights of its own, like a CI server (Section 4), not an agent.

## 14. Changes and the reasons behind code

### Changes

A **change** records pieces of text changed in files at one go, across any lines and files: which files, which pieces of text before and after, by whom (and which agent), when, and in which step. A reason belongs to a change, never to a commit: the protocol knows no commits and works the same with any version control or none.

A change belongs to a ticket and optionally to a step and a variant of it. Like a session, it has a scope of its own below the ticket's, so it moves with the ticket and can be deleted on its own, for example when a captured piece of text held a password. A change has no number.

A change is **anchored by content**, not by line number: for each file, the content hash of the file before and after the change, and for each piece, the changed text before and after and a few unchanged lines above and below it. Line numbers are worked out anew whenever someone looks:

- A later change recorded in hone, such as a line inserted above, shifts the anchor exactly: its file's hash before is the earlier change's hash after.
- A change made outside hone, such as one pulled from a colleague, is followed by comparing the old and the new file, as `git blame` does; usually reliably.
- Text rewritten heavily or moved to another file outside hone may not be found again. hone then shows "assignment uncertain" or "reason no longer found, was here: …" and never guesses silently. The reason itself stays in the history.

A file that is not text keeps its hashes and no pieces. A renamed file is a removed file and a new one.

The protocol defines what is stored for an anchor. How a client finds the lines again is the product's business, so two clients may differ in hard cases. Checks such as "agent changes need a reason" apply at the moment of the change, before anything has shifted.

How changes are captured (an agent hook, an IDE extension, a file watcher, a diff at the end of a step) is the product's business. A change without an agent is a person's change; a change captured only as a diff at the end has no finer steps. Recording changes needs `change.record`.

### Reasons

An agent's change carries its **references** automatically: the session, the step, the sources (a comment, a document, an answered question) and, where the layer allows it, the full session. A written **reason** is optional; for people everything is optional. A layer can tighten this, for example "agent changes need a written reason": the slot `change` judges a recorded change, and its standard plugin rejects a change without a reason where its parameters require one, so the product records it again with a reason.

A reason can be added later, as an event of its own, by anyone with `change.record`, visibly marked as added later. A check that requires a reason applies at the moment of the change, so a reason added later does not satisfy it.

When a later change touches the same line, its reason is shown on top. Earlier reasons are never lost and stay visible below it ("+1 earlier reason"), because a new reason often adds to an old one rather than replacing it. The recording client names the earlier changes whose text the change overwrote, as it found them. Whoever writes the new reason may mark it as **replaces** or **adds to** each of them; unmarked means neither is claimed. A layer can make the mark mandatory for the reason written with the change.

So, for any line of code, hone shows whether a person or an agent wrote it, and why.

A thread can be anchored to a change or a passage of it, and to code in a ticket (Section 11). A change of a step recorded after the step completed counts as a change since completion, like a changed document (Section 8).

Linking changes to commits is the product's (see the product concept).

## 15. Conformance, licenses, governance

Three levels, so that implementations can start small:

1. **Reader:** reads and validates every format (objects, events, the resolved configuration, documents, the content hash, the YAML profile) and computes the state of the objects. A dashboard that only reads is a reader.
2. **Node:** a reader that also judges events at their position: the plugin host for rules (the query function, fuel, the fixed clock and seed), signatures and certificates, rights and exceptions, the rule "only add and tighten", snapshots, and numbers.
3. **Full:** a node that also runs checks over a working copy and language plugins, records changes with their anchors, and installs packages with their manifest checked.

The specification includes JSON Schemas for every format (objects, events, the resolved configuration, plugin input and output, the manifest) and a **conformance test suite** with which every implementation proves its level. Expected results are written independently of any implementation.

**Licenses.** Anyone may do anything with hone, including closed forks and hosted services.

- Code (reference implementation, server, user interface, plugins, packages, schemas, test suite): `MIT OR Apache-2.0`. Whoever wants chooses MIT; whoever needs patent protection chooses Apache-2.0.
- Specification and concept text: CC0 1.0, effectively public domain, with no attribution required.
- Contributions: DCO (Developer Certificate of Origin). Every commit carries `Signed-off-by:` (`git commit -s`). A contributor licence agreement is not needed, because nobody has to relicense.

**Governance.** For now the project founder decides. Changes to the specification go through a public RFC in the repository. A foundation or committee comes only once there is a second implementation. The name is not protected as a trademark; conformance is proven through the test suite, not through the name.

## 16. Open questions and next steps

### Open questions

1. **A shared session format** across agent products, so one product can continue a session another started (Section 13).
2. **Checks across projects** beyond the projects a project names to read: results recorded by a node that may read both projects, allowed by the target's side, counted by a rule, like checks over a working copy (Section 7).
3. **The wire** between nodes and server, once es-dcb's is stable (Section 5).
4. **Requests to es-dcb** (Section 5): a trusted-server mode as default, rules reading declared scopes, a time per position, moving a log from a local machine to a server, moving a scope's events to another scope with their verdicts, engines deleting data whose right to read is lost.
5. **Sharing a single object**: making one ticket, document, or draft readable, and perhaps commentable, for named accounts that are not members of its project, for example an outside expert on one ticket of a security project. It would also allow drafts that only their author and invited accounts see. It adds a second mechanism for seeing beside projects (which only ever adds readers), needs the store to give one scope readers of its own, and its holders cannot judge the object's events, because those rules read the project; they take the verdicts from the store. Until decided, there is no visibility below a project (Section 4).

### Next steps

1. Done: rewrite `spec/`, `schemas/`, and `CLAUDE.md` from this concept, deleting what it no longer contains in explicit commits.
2. Build the port to event store and sync (Section 5) with its two adapters: the local store of a single person and a simple server in trusted mode. It includes judging accounts, devices, layers, members, and roles (Section 4), because the server enforces the rights to read with them.
3. Judge everything else, build the new command line on it, and delete the code, schemas, and test cases of the previous design, in this order: configuration and packages; the host of rule plugins and `hone/core` built as WebAssembly; tickets, workflow, exceptions, and snapshots; documents, discussion, sources, sessions, and changes; checkpoints and moving tickets (Section 5); checks over a working copy and language plugins; the new command line; deleting the previous design with its user interface. Until then the previous implementation stays beside the new one.
4. Redesign the GUI completely: calm, clear, and accessible, starting from a design direction before code (product concept).

## Sources

- MADR (decision format): https://adr.github.io/madr/
- Extism, overview: https://extism.org/docs/overview
- Extism, manifest: https://extism.org/docs/concepts/manifest
- Extism, host functions: https://extism.org/docs/concepts/host-functions
- Wasmtime, fuel (counting executed instructions): https://docs.wasmtime.dev/api/wasmtime/struct.Config.html#method.consume_fuel
- JSON Canonicalization Scheme (RFC 8785): https://www.rfc-editor.org/rfc/rfc8785
- UUIDv7 (RFC 9562): https://www.rfc-editor.org/rfc/rfc9562
- YAML 1.2.2, changes from 1.1: https://yaml.org/spec/1.2.2/ext/changes/
- YAML 1.2.2, specification: https://yaml.org/spec/1.2.2/
- Dynamic Consistency Boundary (the model behind es-dcb's append with a condition): https://dcb.events/
