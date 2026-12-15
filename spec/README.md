# hone specification

Status: draft, rewritten chapter by chapter from the protocol concept (`docs/protocol-concept.md`). Nothing is stable before version 1.

The concept explains why; this specification states what an implementation must do. Where a chapter exists here, it is normative and wins over the concept; a disagreement is a bug in the concept. Until a chapter is rewritten, the concept wins over the chapter of the previous design that still stands in its place.

## Conventions

The key words "MUST", "MUST NOT", "REQUIRED", "SHALL", "SHALL NOT", "SHOULD", "SHOULD NOT", "RECOMMENDED", "NOT RECOMMENDED", "MAY", and "OPTIONAL" in this specification are to be interpreted as described in BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119), [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) when, and only when, they appear in all capitals.

Every rule of the protocol can be checked deterministically, without AI. Whatever two implementations or two nodes must agree on to compute the same state is protocol. A rule that needs Git, a specific ticket system, a specific agent, or a specific server product belongs to a product and is not part of this specification.

Examples are informative. The JSON Schemas under `schemas/` and the test cases under `schemas/tests/` are normative: a schema states the shape of a format, a test case states the result an implementation must produce.

## Conformance levels

An implementation claims one level and proves it with the test cases of that level ([conformance](conformance.md)).

1. **Reader:** reads and validates every format (objects, events, the resolved configuration, documents, the content hash, the YAML profile) and computes the state of the objects.
2. **Node:** a reader that also judges events at their position: the plugin host for rules (the query function, fuel, the fixed clock and seed), signatures and certificates, rights and exceptions, the rule "only add and tighten", snapshots, and numbers.
3. **Full:** a node that also runs checks over a working copy and language plugins, records changes with their anchors, and installs packages with their manifest checked.

## Chapters

| Chapter                           | Content                                                                         | Concept | State                   |
| --------------------------------- | ------------------------------------------------------------------------------- | ------- | ----------------------- |
| [Conformance](conformance.md)     | Levels, test suites, and the format of every test case                          | 15      | Written                 |
| [Data](data.md)                   | Data model, canonical form, YAML profile, IDs, numbers, names, times            | 2, 3    | Written                 |
| [Identity](identity.md)           | Accounts, devices, certificates, signatures, events of weight, agents           | 4       | Written                 |
| [Tenancy](tenancy.md)             | Tenant, layers, projects, members, groups, roles, rights, seeing, exceptions    | 4       | Written                 |
| History                           | Events, order, judging at a position, numbers, scopes, deleting, the store      | 5       | Planned                 |
| [Configuration](configuration.md) | Layer configuration, packages, tightening, the resolved configuration, snapshot | 6       | Planned (design-1 text) |
| Tickets                           | Fields, statuses, relations, moving, time, observed context                     | 7       | Planned                 |
| Workflow                          | Steps, profiles, selection, order, outcomes, rounds, skipping, variants, facts  | 8       | Planned                 |
| [Plugins](plugins.md)             | Slots, rules and checks, the query, capabilities, manifest, runtime             | 9       | Planned (design-1 text) |
| Standard plugins                  | The plugins of `hone/core`: parameters, behaviour, codes                        | 8, 9    | Planned                 |
| Documents                         | Kinds, storage, content hash, lifecycle, templates, links, anchors, editing     | 10      | Planned                 |
| Discussion                        | Approvals, comment threads, mentions, questions                                 | 11      | Planned                 |
| Sources                           | Sources with a fixed state, copies of web pages                                 | 12      | Planned                 |
| Agents                            | Sessions and what agents leave in a project                                     | 13      | Planned                 |
| Changes                           | Changes, anchors by content, reasons                                            | 14      | Planned                 |

The chapters `artifacts.md`, `gates.md`, `process-store.md`, `replication.md`, and `review.md` still describe the previous design (tag `design-1`) and are removed as the chapters above replace them.

## License

This specification is dedicated to the public domain under CC0 1.0 Universal ([LICENSE-CC0](../LICENSE-CC0)).
