# Agents

Level: Reader for the formats and the state; Node for judging the events of this chapter. Schemas: `schemas/events/session.created.schema.json` and `session.shared.schema.json`, `schemas/state/session.schema.json`, and the parts `agents` and `sessions` of `schemas/config/layer.schema.json` and `resolved.schema.json`. Test cases: `schemas/tests/payloads/` and `schemas/tests/state/` ([conformance](conformance.md)).

This chapter defines what agents leave in a project: sessions and agent documents. How an event names an agent, and what an agent may not do, is defined in [identity](identity.md), rules 22 to 24; whether an agent may complete a step in [workflow](workflow.md); that agents draft questions but never submit or move them in [discussion](discussion.md). No agent runs in hone or on a server; connecting an agent is the product's business.

## Sessions

1. A **session** is the shared context of agent work on a ticket. It belongs to one ticket, OPTIONALLY to one step of it, and to one account, the person the agent worked for. It holds the agents it ran with, decisions made, questions raised, files touched, sources, and, unless a layer forbids it (rule 11), the full conversation.
2. A session stays on the person's device until it is shared. hone knows a session only from its first sharing on: a session that was not shared is lost with its device. That the product shares a session at the latest when its step completes is the product's duty; no rule can check it.
3. `session.created`, in the ticket's scope, names the session's ID and creates the scope `project/<project>/ticket/<ticket>/session/<session>` ([history](history.md)). The ID MUST NOT be the ID of a session of the ticket (`entry-taken`). It names OPTIONALLY:
   - `step`, a step of the ticket's configuration (`step-unknown`), so the ticket MUST be submitted (`ticket-draft`) and have a configuration (`configuration-missing`);
   - `continues`, a session of the same ticket whose `session.created` was accepted (`object-unknown`).

   Its account is the session's account. The event needs `session.write` on the project and is otherwise not judged by the configuration.

4. `session.shared`, in the session's scope, adds a **part** to the session: what is new since its last part. It names `agent`, the agent the part's conversation ran with, `{ "product": …, "model"?: … }`, which need not be the `agent` of the event's envelope: a person may share by hand. It names OPTIONALLY:
   - `conversation`: the part's conversation in the agent product's own format, `{ "format": …, "content": … }`, where `format` is the name the product of `agent` gives its format and `content` the text. hone never reads or checks it; how the parts of a conversation are joined follows from its format;
   - `removed`: how many messages the person removed before sharing, at least 1. It is shown, never checked; the removed messages never leave the device;
   - `decisions`: decisions made, each a text;
   - `questions`: questions of the project, each of which MUST have an accepted `question.drafted` in the project's scope (`object-unknown`);
   - `files`: files touched, each a `path` and OPTIONALLY a `repository`, following the path rules of [tickets](tickets.md), rule 28;
   - `sources`: sources, judged as [sources](sources.md) defines;
   - `ended`: `true` for the session's last part.
5. `session.shared` needs `session.write` on the project. Its account MUST be the session's account (`not-session-owner`). The session MUST NOT have an accepted part with `ended` (`session-ended`). It is not judged by the configuration.
6. The checks of rules 4 and 5 run in this order: the account, the end, the conversation (rule 11), the questions in the order of their list, the sources. The first failure rejects the event with its code.
7. Handing a session over to another person is sharing it; the protocol names no recipient. Anyone with `session.write` on the project **continues** a session with their own agent by creating a session of their own that names it in `continues`. Which sessions continue a session is computed, never stored.
8. A session is deleted with `scope.deleted` ([history](history.md), rule 19), for example when a message held personal data. It moves with its ticket ([tickets](tickets.md), rule 23), because its scope lies below the ticket's.

## References to a session

9. A session is cited as the source `{ "session": … }` ([sources](sources.md)): with the parts accepted before the citing event. Because a session reaches hone only when it is shared, an event written during a session may name a session that is not found; it is shown, never checked.
10. A comment thread on a session is written in the session's scope and anchored to the session ([discussion](discussion.md), rule 7).

## The full conversation

11. `sessions` in a layer's configuration is a setting ([configuration](configuration.md)). Storing the full conversation is **forbidden** in a project at a position when a layer of the project's path sets `sessions.conversation` to `false` at that position. Then a `session.shared` that names `conversation` MUST be rejected (`conversation-forbidden`), in every ticket of the project, running ones included. Parts already accepted stay; a layer that wants them gone deletes their sessions.
12. `sessions.conversation` is marked `tighten: false`: a lower layer may set `false` where an upper layer sets `true` or nothing, and setting `true` below a `false` changes nothing, because one `false` on the path forbids it.

## Agent documents

13. **Agent documents** are process configuration under `agents` ([configuration](configuration.md)), resolved and frozen with a ticket like the rest:
    - `instructions`: a list of instructions, each `{ title, text }`;
    - `skills`: skills by name, each `{ description, text, files? }`: when an agent uses it, its main text, and OPTIONALLY further files of text by a path relative to the skill that follows the path rules of [tickets](tickets.md), rule 28;
    - `profiles`: agent profiles by name, each `{ description, text }`.
14. Agent documents are layered by **appending**. `instructions` is marked `add`, so the resolved list holds the instructions of the top layer first and those of each lower layer after them. `skills` and `profiles` are marked `add` and their entries are fixed: a lower layer adds a skill or a profile of a new name, and one of a name set above MUST state it unchanged; anything else is a conflict ([configuration](configuration.md), rules 15 and 16). The origin of each instruction, skill, and profile follows from the origins of the resolved configuration ([configuration](configuration.md), rule 17).
15. hone cannot check whether an appended text contradicts one from above. How the product hands the joined documents to a concrete agent is the product's business. A product that writes the files of a skill to a disk MUST resolve each path and check that it stays below the skill's directory.

## State

16. The **state** of a session at a position is computed from the accepted events of its scope and of its ticket's scope up to that position and matches `schemas/state/session.schema.json`:
    - `session`, `project`, and `ticket`;
    - `account`, the account of its `session.created`, and `step` and `continues` where it names them;
    - `ended`: whether an accepted part names `ended`;
    - `parts`: each accepted part's `agent`, and its `removed` and `conversation` where it names them, in the order of their positions;
    - `decisions`, `questions`, `files`, and `sources`: the entries of the accepted parts in the order of their positions, each once, compared as data, each list present only when it has entries.

    Which sessions continue it and where it is cited are computed, never stored.

## Codes

| Code                     | Meaning                                                               |
| ------------------------ | --------------------------------------------------------------------- |
| `not-session-owner`      | An account other than the session's adds a part to it                 |
| `session-ended`          | A part is added to a session whose last part was shared               |
| `conversation-forbidden` | A part carries the full conversation where a layer forbids storing it |
