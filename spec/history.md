# History

Level: Reader for the envelope, positions, and the state; Node for judging events at their position. Schemas: `schemas/event.schema.json`, `schemas/events/protocol.changed.schema.json`, `schemas/events/scope.deleted.schema.json`. Test cases: `schemas/tests/events/` and `schemas/tests/payloads/` ([conformance](conformance.md)).

Everything that happens in hone is an event. This chapter defines the envelope of an event, the one order of a tenant's events, how an event is judged at its position, scopes, numbers, deleting, the protocol version, and what hone needs from the store below.

## Events

1. An **event** is an object with these members:

   | Member       | Content                                                                          |
   | ------------ | -------------------------------------------------------------------------------- |
   | `id`         | REQUIRED. The event's ID ([data](data.md)), created by the writing device        |
   | `scope`      | REQUIRED. The scope the event belongs to (rule 14)                               |
   | `type`       | REQUIRED. The event type, a qualified name defined by a chapter, or an extension |
   | `account`    | REQUIRED. The ID of the account responsible ([identity](identity.md))            |
   | `agent`      | OPTIONAL. The agent that acted for the account ([identity](identity.md))         |
   | `device`     | REQUIRED. The ID of the device that wrote and signed it                          |
   | `payload`    | REQUIRED. An object; its schema is `schemas/events/<type>.schema.json`           |
   | `signatures` | REQUIRED. The signatures ([identity](identity.md))                               |

   Further members exist only as extensions `x-<name>`.

2. Events are never changed. A correction, an undo, or a deletion is a later event.
3. An event is checked in this order, the first failure deciding the code: its envelope MUST match `schemas/event.schema.json` (`invalid-envelope`); its type MUST be defined by this specification or be an extension (`type-unknown`); the payload of a defined type MUST match the schema of its type (`invalid-payload`). An invalid event is rejected at its position like any other rejected event.
4. An **extension event** (type `x-…`) is stored, ordered, and verified ([identity](identity.md)) like any event, and its account MUST be a member of the layer or project its scope belongs to, for the scope `tenant` of the top layer, and for a personal layer be its account (`right-missing`). Its payload is not checked, and no rule of the protocol depends on it.

## Order

5. All events of a tenant have **one order**. Each event that the store accepts gets a **position**, an integer counted from 1 without gaps, and a **time** ([data](data.md)). The time of a position is never earlier than the time of the position before it.
6. One place assigns positions: the server once several people work together, or the machine of a single person while they work alone. When a server takes over, the whole history moves to it with its positions unchanged.
7. The position and its time are not part of the event and not covered by its signatures. A **positioned event** is the object `{ "position": …, "time": …, "event": … }`.
8. The events of one device get positions in the order in which the device submitted them.
9. An event ID MUST NOT be positioned twice: the store MUST refuse an event whose ID it has positioned, and answers the same event submitted again with the position it has. Because an object has the ID of the event that creates it ([data](data.md)), this keeps the IDs of objects and thereby scopes apart, also where no node can read both. A node that holds two events with the same ID rejects the later one (`id-taken`); it rejects with the same code an event whose ID `tenant.created` names for the account it creates.
10. The time inside an event's ID is the device's claim. Rules use only the time of the position.

## Judging

11. Every node judges every event it holds at its position, against the history up to the position before it. Judging is deterministic: every node that holds the same history reaches the same **verdict**, `accepted`, or `rejected` with a code. Where a chapter defines a **result** for an event type, an accepted verdict of that type also carries the result its rule plugins return ([plugins](plugins.md)); the result is part of the verdict, and a node that takes verdicts as given takes the result with them.
12. The checks, in this order, the first failing one deciding the code:
    1. the envelope and the payload (rule 3);
    2. the scope: the event's type belongs in a scope of this kind (`scope-mismatch`), the scope's object exists, that is, its creation was accepted at an earlier position (`object-unknown`), and the scope is not deleted (`scope-deleted`);
    3. the signatures and the account ([identity](identity.md));
    4. the rights ([tenancy](tenancy.md));
    5. the rules of the core named in the chapters, such as "only add and tighten" ([configuration](configuration.md));
    6. the rule plugins of the configuration the event is judged by ([configuration](configuration.md), [documents](documents.md), [plugins](plugins.md)).
13. A rejected event keeps its position and stays visible with its code, but it does not change the state of any object. A later event that relied on it is judged at its own position like any other. No node resubmits an event; submitting again is an account's decision and writes a new event.

## Scopes

14. Every event belongs to exactly one **scope**:

    | Scope                                                 | Holds                                                                                  |
    | ----------------------------------------------------- | -------------------------------------------------------------------------------------- |
    | `tenant`                                              | The tenant, accounts, keys, devices, project keys, the authority, the protocol version |
    | `layer/<layer>`                                       | A layer's configuration, members, groups, roles, and the layers below it               |
    | `project/<project>`                                   | The creation of its drafts and the number records of its objects                       |
    | `project/<project>/ticket/<ticket>`                   | A ticket with its steps, exceptions, comments, sessions, changes, and time             |
    | `project/<project>/document/<document>`               | A document with its edits, approvals, and comment threads                              |
    | `project/<project>/question/<question>`               | A question with its answers and its thread                                             |
    | `project/<project>/page/<page>`                       | A copy of a web page ([sources](sources.md))                                           |
    | `project/<project>/ticket/<ticket>/session/<session>` | A session of agent work on the ticket ([agents](agents.md))                            |
    | `project/<project>/ticket/<ticket>/change/<change>`   | A change of the ticket with its reasons ([changes](changes.md))                        |

    `<…>` is the ID of the layer, project, or object. A personal layer has the scope `layer/<account>`. Each chapter names the scope of every event type it defines.

15. A scope belongs to the layer or project it names or lies below. An event in the scope of a layer, ticket, document, question, page, session, or change concerns that layer or object; its payload does not name it again, unless a chapter says so.
16. A rule judging an event reads, up to the position before the event:
    - for every event: the scope `tenant` and the scope of the top layer, which hold the accounts, the rights of the tenant, and the allowed key types;
    - for an event in a layer's scope, also the scopes of the layers of its path ([tenancy](tenancy.md)), and for an event in the scope of a personal layer, that scope;
    - for an event in a project or below it, also the scopes of the layers of the project's path, the project's scope and every scope below it, the same of each project it names to read ([configuration](configuration.md)), and the scopes of the personal layers, which a ticket's snapshot is resolved from.

    It reads nothing else. A reference to anything outside is shown, never checked.

## Numbers

17. A ticket, a question, and a document begin as a **draft**: an event in the project's scope creates the object and its scope, without a number. Everything else about the object is written in the object's own scope. **Submitting** it writes the **number record**, an event in the project's scope that names the object's ID; a document's kind is the one its draft names. Each chapter names the events that are number records of its objects. A draft is never judged by the configuration of its object, except that a document's draft names a kind of it ([documents](documents.md)); submitting it is.
18. The number of an object is 1 plus the number of accepted number records of the same counter before its record's position: tickets and questions per project, documents per project and document kind ([data](data.md)). A record that is rejected gets no number and takes none. A number is never given again, also after the object is deleted or moved. An object that arrives from another project gets a number of the target's counter by its arrival record ([tickets](tickets.md)).

## Deleting

19. `scope.deleted` deletes a scope at its position, with a REQUIRED reason. It names a ticket, document, question, page, session, or change scope and is written in the project's scope, or it names a project scope and is written in the scope of the project's layer. It needs `scope.delete` on the project, or on that layer for a whole project, and is an event of weight. Deleting a project's scope also deletes the scope `layer/<project>` with its configuration, members, groups, and roles; the key of the project stays taken ([tenancy](tenancy.md)).
20. From the position of `scope.deleted` on, every node MUST remove the payloads of the events of the deleted scope and of every scope below it; their positions, IDs, and verdicts remain. A later event in a deleted scope MUST be rejected (`scope-deleted`). The deletion event itself is never deleted.
21. A node that joins after a deletion cannot judge the events before it again. It starts from a **checkpoint**: the state of the objects and the verdicts of every position up to a position after the deletion, provided by a node whose account holds `checkpoint.provide` on the top layer. The joining node MUST check the checkpoint against the hashes the store keeps of the deleted records, and judges every later event itself. The format of a checkpoint belongs to the wire between nodes and is defined with it. A node takes from a checkpoint in the same way every verdict it cannot reach because it does not read what the rule reads: of a moved scope (rule 22), and of an event in a project that names a project to read which the node may not read ([tenancy](tenancy.md), rule 31).

## Moving scopes

22. Moving a layer or project ([tenancy](tenancy.md), rule 8) moves no event. From the position at which the move completes, the path of the moved layer and of everything below it holds the new parent's path: the store MUST deliver the scopes of that path to their readers and MUST stop delivering the scopes of the old path that are not on the new one.

    Moving a ticket to another project ([tickets](tickets.md)) moves the events of its scope and of every scope below it, such as its sessions and changes, and of the scopes of the questions that arose in it, to scopes of the target project. From the position at which the move completes, the store MUST deliver these events to the readers of the target scope and MUST remove them at the old place as rule 20 removes a deleted scope. An event is not rewritten by moving: its `scope` member still names the old scope, and its signatures stay valid. A node judges an event that names the old scope of a moved scope as an event of the new scope. A node that cannot read the old project MUST NOT judge the moved events again; it takes their verdicts from the store, as from a checkpoint (rule 21).

## Protocol version

23. `tenant.created` states the tenant's protocol version ([tenancy](tenancy.md)). `protocol.changed` raises it, in the scope `tenant`; it needs `layer.configure` on the top layer and is an event of weight. A version lower than or equal to the current one is rejected (`protocol-not-raised`).
24. Every event is judged by the rules of the version in force at its position. A node that does not implement that version MUST NOT judge events from that position on and MUST show that it stopped.

## What hone needs from the store below

25. hone defines no store and no wire. Until the wire of es-dcb is stable, the wire between nodes and the server belongs to the implementation. The store below MUST provide:
    1. one order per tenant, with a position and a non-decreasing time for every event (rule 5);
    2. the order of submission for the events of one device (rule 8);
    3. appending with a condition: only if nothing matching a query was added since a position;
    4. for a node's own events, the position, or the reason the store refused them;
    5. reading and subscribing from a position, per scope;
    6. scopes with rights to read and to write, enforced by the store (rules 14 to 16 and [tenancy](tenancy.md));
    7. deleting a scope at a position, keeping a hash of every deleted record (rules 19 to 21);
    8. for each rule, reading the scopes of rule 16;
    9. moving the events of named scopes, and of every scope below them, to other scopes at a position, unchanged and with their positions and verdicts, and removing them at the old place (rule 22);
    10. changing at a position which scopes the readers of a moved layer or project receive (rule 22);
    11. refusing an event whose ID is positioned (rule 9);
    12. fetching content by its hash, such as the files of a package ([configuration](configuration.md)), which events name but do not carry, for a node whose account may read an event that names it;
    13. taking over a history with its positions, times, and events unchanged (rule 6);
    14. removing what a node holds of a scope once its account loses the right to read it, as far as the node cooperates ([tenancy](tenancy.md));
    15. refusing an event that names a package whose files it does not hold ([configuration](configuration.md), rule 10).

## Codes

| Code                  | Meaning                                                       |
| --------------------- | ------------------------------------------------------------- |
| `invalid-envelope`    | An event does not match the schema of the envelope            |
| `type-unknown`        | An event has a type that is neither defined nor an extension  |
| `invalid-payload`     | A payload does not match the schema of its event type         |
| `id-taken`            | An event has an ID that is already given                      |
| `scope-mismatch`      | An event's type does not belong in a scope of this kind       |
| `object-unknown`      | A scope's object, or an object an event names, does not exist |
| `scope-deleted`       | An event is written in a deleted scope                        |
| `protocol-not-raised` | A protocol version is not higher than the current one         |
