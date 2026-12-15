# hone

hone is a project management system for software teams that work with AI agents: tickets, steps, documents, knowledge, and the reasons behind code. It consists of an open protocol and a Rust reference implementation. See `README.md`.

## Status

Design phase. The protocol concept is `docs/protocol-concept.md`; the product concept (not normative) is `docs/product-concept.md`. The normative specification is rewritten chapter by chapter in `spec/` from the protocol concept and wins where a chapter exists (test case formats: `spec/conformance.md`); its JSON Schemas, conformance test cases, and the standard packages are in `schemas/`. Do not invent protocol rules: if the concept does not answer a question, ask.

The previous design is tagged `design-1`. Its schemas and test cases live under `schemas/design-1/` only so that the code of that design stays green; they are removed together with that code when hone is rebuilt on the event-store port. Do not extend them.

Until v1 nothing is stable: every layer (protocol, schemas, implementation) may be changed or rebuilt from scratch. Do not keep a design because it already exists or to preserve compatibility; propose the better design. Decisions already taken are still not reopened silently: name the change and ask.

Run the tests with `cargo test`. Build tooling in Rust; throwaway generator scripts (bash, jq) live outside the repository.

A step of concept Section 16 follows the skill `hone-step` (`.claude/skills/hone-step/`).

## Protocol versus product

Keep a strict line between the two. The rule: whatever two implementations or two nodes must agree on to compute the same state is protocol.

- **Protocol** (normative, `spec/` and `schemas/`): data formats of every object and event; the order of events and how rules judge an event at its position; what hone needs from the event store below; layers, the resolved configuration, and "only add and tighten"; identity, signatures, roles, rights, and exceptions; slots, the plugin contract, capabilities, and the package manifest; what agents leave in a project (sessions, actions on behalf of a person, questions, reasons); changes and their anchors. Every rule is checkable deterministically, without AI.
- **Product** (not normative, `docs/product-concept.md`): the command line, the GUI, the server and its administration, the event store and its wire until es-dcb's wire is stable, contexts and credentials on a device, the plugin runtime, connecting agents (MCP, ACP), capturing changes and linking them to commits, connectors to other ticket systems, the code graph, measurements, and infrastructure.

A rule that needs Git, a specific ticket system, a specific agent, or a specific server product belongs to the product, never to the protocol.

The project lives in hone, the repository holds the code: no configuration, tickets, or roles in the repository (no `.hone/` directory), only code and documents of kinds a layer stores there. Working together goes through a server; there is no shared folder and no Git branch for exchanging events. hone reaches its event store through a port shaped after es-dcb (`~/projects/es-dcb`, terms in `crates/es-dcb-sync/CONTEXT.md`); requests to es-dcb are recorded, never made by changing that repository.

## Terms

Use the concept's terms exactly: tenant, layer, project, account (a person or a bot), member, group, role, right (`<object>.<action>`), device, node, scope, position, document, document kind, step, profile, round, variant, slot, rule, check, package. Never "user" for an account, never "artifact" for a document.

## Conventions

- English everywhere: code, comments, documentation, commit messages.
- Every commit carries a DCO sign-off (`git commit -s`).
- Code is `MIT OR Apache-2.0`. Specification and concept text under `spec/` and `docs/` is CC0 1.0.
- Specification chapters use the BCP 14 key words, one file per area, following the concept's sections.
- Rust: `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` must pass. After a change under `plugins/` (a workspace of its own for `wasm32-wasip1`), its checks in `plugins/README.md` must pass too, and the rebuilt `.wasm` goes into every test case that uses it. After a change under `gui/` (a workspace of its own for the desktop GUI), or to the JSON of a command it calls, its checks in `gui/README.md` must pass too.
- Commits are split into concept, feat, test, and docs. Each commit builds and passes on its own: verify with `git stash push --keep-index --include-untracked`, and keep the fixtures a feat change needs in the feat commit. Delete what the concept no longer contains in explicit commits.
- Markdown, JSON, and YAML are formatted with Prettier (pinned in `package.json`): `npm run format`, checked with `npm run format:check`. Fixtures whose exact bytes are under test are excluded in `.prettierignore`.
- Deep modules with narrow interfaces. Few public symbols that hide a lot of complexity.
- YAML follows the strict YAML profile of the specification (no anchors, aliases, tags, floats, duplicate keys, or ambiguous plain scalars).

## Implementation invariants

- Paths from an untrusted state (a working copy, a package, a checked directory) are canonicalized and must stay under their root before hone mounts, copies, or reads them. A symbolic link can point anywhere.
- For an untrusted path, check the opened file, not only the path: it is a regular file with one link, and its device and inode match the canonical path below the root. Between a check and the open, a writer can swap in a link, a hard link, or a FIFO. Use `log::open_below`.
- `hone-core` works inside a tokio runtime, because the MCP server calls it from one. Work that blocks on a runtime (WASI in wasmtime) runs on a thread of its own.
- A request is validated before anything is created on disk, so a rejected call leaves no trace.

## Tests and fixtures

- Expected values are computed independently of the code under test: canonical JSON with `jq -cS`, hashes with `sha256sum`, expected findings and states written by hand.
- A negative case asserts its exact code or message. A positive case is built so that a plausible wrong implementation turns it red; for security properties, confirm it with a quick mutation of the code.
- Each test uses a temporary directory of its own name and removes it.
- Fixture directories hold at least one file, because Git keeps no empty directories. Hashed and deliberately malformed fixtures are listed in `.prettierignore`.
