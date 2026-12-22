# hone product: concept

Status: draft, as of 2026-12-22. This document is **not normative**. It describes what hone's reference implementation builds on the protocol (`docs/protocol-concept.md`) and how. Another implementation may do all of it differently. Details are written when the product is rebuilt on the redesigned protocol; this document fixes only the direction.

## 1. Parts

- **Command line** `hone`: every function of the protocol, each with `--json`, so other tools and the GUI build on it.
- **Server**: a Docker container that orders the events of its tenants and holds the keys in trusted mode. It must be easy to set up, because working together needs it.
- **Desktop GUI**: see Section 6.
- **MCP server**: the same functions for agents, under the account of the person using the agent.
- **Standard plugins**: `hone/core` and `hone/standard`, and language plugins for Rust, TypeScript and JavaScript, Python, PHP, and Dart.

## 2. Store and sync

hone reaches its event store and sync through a port shaped after es-dcb: scopes, one order, append with a condition, own events confirmed or rejected, read and subscribe from a position. Until es-dcb is ready there are two adapters: the local store of a single person, whose own machine assigns the order, and a simple server that assigns a position to every event, without encryption (trusted mode). es-dcb becomes the third adapter. The store never interprets events: hone judges them and tells the store what to delete or move.

Both adapters keep a tenant in one SQLite file, and so does the copy a device holds of a tenant on a server. Several hone processes on one machine use the file at the same time. What a deletion removes is overwritten in the file, not only marked as free. A device without a connection keeps its events in the file until the server gives them a position or refuses them. When its account may no longer read a scope, the device removes that scope from its file; when it gains one, it fetches it from the beginning and judges again. A device the server turns away, such as a revoked one, keeps its file and its waiting events and says so. A device names the last record it knows, and a server that has another one there, for example after restoring an old backup, declines, so that two histories are never mixed. The way out is a new copy, which takes over the device's own events that never got a position and submits them again; events that only the restored server lost are shown as lost and are never submitted again by themselves.

When a single person starts working with others, their whole history moves to the server with its positions and times unchanged, once, and only to a server that does not have the tenant. An SSH key that the server lets create tenants signs the address of the server, the tenant, and the hashes of the whole history, because positions and times carry no signature of their own: whoever only holds a copy cannot place it on a server, whole or shortened. The server checks the order, the times, and the IDs, and judges every event itself. Events of deleted projects arrive empty, and the server leaves their verdicts open until it has a checkpoint; an event that is empty without a deletion is refused. The files of the packages the history names move with it. Once a move begins, the file remembers the server's address: while its end is open, only a move to the same server, and only that server's answer, settles it.

With the move, hone creates a bot account for the server in the tenant, with a device of its own and a role that holds only `checkpoint.provide`. The server signs with it the verdicts a device cannot reach itself (protocol concept, Section 5). A new tenant reaches a server the same way: it is created on the machine and moved at once, in one command. From then on only the server assigns positions. A copy of the file made earlier does not know that; hone cannot prevent someone from working on in it.

Content such as the files of a package goes only to a device whose account may read an event that names it, and the server gives no position to an event that names a package whose files it does not hold.

A single person backs up through an export, one event per line (NDJSON), or the backup of their machine. There is no shared folder and no Git branch for exchanging events.

## 3. Devices and keys

Per tenant, a device keeps a **context**: the server address, the account, a reference to the SSH key (or the SSH agent that holds it), and the device key. It lives in the platform's configuration directory, never in a project. A person working for several clients has one context per client. Who holds a tenant's authority key stays invisible to a single person. The device key and the authority key lie in the system's keyring, and where there is none, such as on a CI server, in a file only its owner reads; hone says which.

A device logs in to a server with its device key: the server sends a random challenge, and the device signs it, and then every request. There are no passwords and no tokens, so there is no second secret to lose, and revoking a device shuts it out at once. A device that is not certified yet can only ask to be: it submits its request and reads only the accounts and keys of the tenant. The server's configuration lists the SSH keys that may bring a tenant to it.

Company login (SSO) can be added as an extension that ends in the same keys.

hone keeps the SSH key unlocked for events of weight for a short time or one action, like `sudo`.

## 4. Connectors

Connectors to Jira, GitHub, and other ticket systems sync in both directions whatever the other system can represent. By default only comments and status go out; steps, notes, and sessions stay in hone. Which fields a connector syncs is defined by the connector. A connector runs as a node with the server in trusted mode, or as a node the tenant runs and grants read rights in end-to-end mode.

## 5. Agents, changes, and code

- hone connects any local agent over MCP and ACP and translates the agent product's session format into the session of the protocol.
- Changes are captured by agent hooks, an IDE extension, a file watcher, or a diff at the end of a step.
- **Changes and commits.** hone matches a change to commits by the content of the changed text, not by line numbers or commit hash, so the link survives shifted lines, rebase, and squash, and one change can land in several commits. It shows views such as "all reasons in this commit". An optional one-line marker in the commit message (`Hone: #42/implementation`) is a fallback and can be switched off per project.
- hone opens the IDE at the right state for a step and shows the working state while the step runs, even before a commit.
- Which files belong to a working copy for its hash: the files Git tracks, or without Git every file not ignored.
- A CI server is a bot account: it reads tickets and configuration from hone and records check results.

## 6. GUI

The GUI is **redesigned completely**: a new design direction, a new visual language, a new layout, not an adjustment of the current one. The current GUI is too loud and too hard to read: bright colours and hard contrasts everywhere. The new one is modern, calm, and clear. The current GUI is deleted with the previous design; the new one starts from its design direction.

**Direction.**

- Calm: muted surfaces, one restrained accent colour, colour only where it carries meaning (an error, a warning, a state). Few borders, structure through space and alignment.
- Clear: one main task per view, a clear hierarchy of type, little on screen at once, details on demand.
- The redesign starts with this direction and a small set of design tokens (colour, type, spacing), agreed before any code.

**Accessibility is a requirement, not an addition.**

- Text meets WCAG 2.2 level AA contrast (4.5:1 for body text, 3:1 for large text and controls). Calm means muted surfaces and few colours, never faint text. A high-contrast theme is offered for those who need it.
- Everything is reachable by keyboard with standard shortcuts and a visible focus; the mouse works as well.
- Semantic structure and ARIA where needed, so screen readers work. The GUI renders in the system web view (Dioxus desktop), which passes the accessibility tree to the platform's screen readers; this is checked early with Orca on Linux and NVDA on Windows, before the views are built.
- No meaning by colour alone; respects the system's settings for reduced motion, text size, and light or dark mode.

**Contents.**

- A scratchpad reachable from everywhere, private until shared, with several pages to sketch, discard, or turn into a ticket or a project document with one action.
- The step view: context on the left, the editor in the middle, the agent and the history on the right.
- Agent questions one at a time with everything needed to answer them; the agent suggests where to move a question, the person confirms.

## 7. Code graph, measurements, infrastructure

In roughly this order: which code a ticket touches or will touch, architecture rules as checks (through language plugins), measurements over time (complexity, coupling), and an overview of how the code fits together. Services, databases, and queues are extracted where the project already describes them (Docker Compose, Terraform, Kubernetes) and completed by hand. Everything is shown with cartogram, so one sees which code runs where and which parts a ticket touches. Measurements are recorded in hone as product events (`x-…`) by the node that measured them.

## 8. Further

Search, notifications, archiving (not loading old data on a device), filters such as "open tickets", the AI-drafted summary of a review, and a catalog of plugin packages are product features. So is a view for working through exceptions: those requested, those granted but not yet used, and those that lapsed when a ticket switched to the current configuration. How work arrives as pull requests (one unit, design first, stacked) is a recommendation the product may offer.
