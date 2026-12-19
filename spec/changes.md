# Changes

Level: Reader for the formats and the state; Node for judging the events of this chapter; Full for recording changes with their anchors. Schemas: `schemas/events/change.created.schema.json`, `change.recorded.schema.json`, and `reason.added.schema.json`, the form `code` of `Source` in `schemas/common.schema.json`, the slot `change` of `schemas/config/layer.schema.json`, and `schemas/state/change.schema.json`. Test cases: `schemas/tests/common/`, `schemas/tests/payloads/`, `schemas/tests/state/`, and `schemas/tests/rules/reasons/` ([conformance](conformance.md)).

This chapter defines changes, their anchors by content, reasons and their marks, the slot that judges a recorded change, the changes of a step, and code as a source. Threads on a change and on code, and approvals of code, are defined in [discussion](discussion.md); the content of documents stored in the repository in [documents](documents.md); the plugins `reasons`, `bound`, and `api` in [standard plugins](standard-plugins.md). How changes are captured (an agent hook, an IDE extension, a file watcher, a diff at the end of a step), how a client finds their lines again, and how they are linked to commits is the product's business.

## Changes

1. A **change** records pieces of text changed in files at one go, across any lines and files. It belongs to one ticket and OPTIONALLY to one step and one variant of it. Its account and its agent ([identity](identity.md), rule 22) are those of its `change.recorded`; a change without an agent is a person's change. A reason belongs to a change, never to a commit: the protocol knows no commits. A change has no draft and no number.
2. `change.created`, in the ticket's scope, names the change's ID and creates its scope `project/<project>/ticket/<ticket>/change/<change>` ([history](history.md)). The ID MUST NOT be the ID of a change of the ticket (`entry-taken`). It names OPTIONALLY:
   - `step`, a step of the ticket's configuration (`step-unknown`), so the ticket MUST be submitted (`ticket-draft`) and have a configuration (`configuration-missing`);
   - `variant`, a variant of the ticket ([workflow](workflow.md), rule 24) (`entry-unknown`).

   It needs `change.record` on the project and is otherwise not judged by the configuration.

3. `change.recorded`, in the change's scope, holds the change's content: `files`, and OPTIONALLY `overwrites` (rule 10), `reason`, `replaces` and `adds-to` (rule 11), and `sources`, judged as [sources](sources.md) defines. It needs `change.record` on the project. A change is recorded once: a `change.recorded` in the scope of a change whose `change.recorded` was accepted MUST be rejected (`change-recorded`). A machine writes `change.created` and `change.recorded` one after another.
4. Each entry of `files` is a file the change changed: its `path` and OPTIONALLY its `repository`, following the path rules of [tickets](tickets.md), rule 28; `from` and `to`, the SHA-256 of the file's bytes before and after the change, written as a hash ([data](data.md)), as a line of the tree hash computes it ([plugins](plugins.md), rule 7); and OPTIONALLY `pieces`. `from` is absent for a file the change created, `to` for a file it removed; one of them is present. A renamed file is a removed file and a created one. Two entries MUST NOT name the same path in the same repository (`file-repeated`).
5. Each entry of `pieces` is a piece of text changed: `before`, the text before the change, and `after`, the text after it, not both empty; and OPTIONALLY `above` and `below`, unchanged lines directly above and below the piece. How many lines `above` and `below` hold is the product's choice. A file whose content is not UTF-8 text has no pieces. A piece holds no line number.
6. The checks of rules 3 to 5 and 11 run in this order: the recording, the files in the order of their list, the marks, the sources. The first failure rejects the event with its code. Then the plugin of the slot `change` judges it (rule 13).

## Anchors by content

7. A piece is **anchored by content**: by its file and the file's `from`, its `before`, and its `above` and `below`. Line numbers are worked out anew whenever someone looks, never stored. A later change in hone whose file has a `from` equal to an earlier change's `to` follows it exactly. A change made outside hone is followed by comparing the old and the new file. How a client finds the lines again is the product's business, so two clients may differ in hard cases; a client that does not find a piece again shows that it is not found and does not assign it silently.

## Reasons

8. A change carries its **references**: the step and the variant of its `change.created`, and its sources, among them the session it was made in as `{ "session": … }` ([agents](agents.md), rule 9). A written **reason** is OPTIONAL: `reason` in its `change.recorded` is the reason given with the change.
9. `reason.added`, in the change's scope, adds a reason later: `text`, and OPTIONALLY `replaces`, `adds-to`, and `sources`, judged as [sources](sources.md) defines. It needs `change.record` on the project; any account with it may add one. The change MUST have an accepted `change.recorded` (`change-unrecorded`). The checks run in this order: the recording, the marks (rule 11), the sources; the first failure rejects the event with its code. It is not judged by the configuration. That a reason was added later follows from its event; it is computed, never stored.
10. `overwrites` names the earlier changes whose text the change's pieces overwrote, as the recording client found them. They are shown, never checked: a repository may serve several projects, so an earlier change need not be found ([sources](sources.md), rule 5).
11. A reason MAY **mark** earlier changes: `replaces` names those whose reasons it replaces, `adds-to` those whose reasons it adds to. Every entry MUST be an entry of the change's `overwrites`, and a change MUST NOT stand in both lists (`mark-invalid`). An earlier change the reason does not mark is neither replaced nor added to.
12. Reasons are never removed by later ones: every reason of every change stays visible, the latest on top. How a client shows them is the product's business.

## The slot `change`

13. The slot `change` ([plugins](plugins.md)) judges `change.recorded` with the configuration of the ticket ([configuration](configuration.md)), after the rules of this chapter. Its result is none. A change of a ticket without a configuration is not judged by it. Its standard plugin, `hone/core/reasons`, can require a reason for the changes of agents, of people, or both, and marks where a change overwrote earlier changes with reasons ([standard plugins](standard-plugins.md)).
14. The slot judges a change at its position, before anything has shifted: a reason added later never satisfies it. A rejected change stays visible with its code ([history](history.md), rule 13); a product that records the change again writes a new change.

## Changes of a step

15. The **changes of a step** S of a ticket T at a position are the changes of T whose `change.created` names S or no step, whose `change.recorded` is accepted before that position, whose variant, where they name one, is not rejected at that position, and whose scope is not deleted.
16. Which code a ticket touches follows from the files of its changes; it is computed, never stored.

## Code as a source

17. Code is cited as the source `{ "code": …, "repository"?: …, "hash": …, "quote"?: … }` ([sources](sources.md)): the file at the path `code`, in the repository named or in the one without a name, whose bytes have the SHA-256 `hash`, and OPTIONALLY in `quote` the lines relied on. hone holds no files, so a code source is never found and is shown, never checked.

## Moving and deleting

18. A change moves with its ticket ([tickets](tickets.md), rule 23), because its scope lies below the ticket's. It is deleted with `scope.deleted` ([history](history.md), rule 19), for example when a captured piece of text held a password.

## State

19. The **state** of a change at a position is computed from the accepted events of its scope and of its ticket's scope up to that position and matches `schemas/state/change.schema.json`:
    - `change`, `project`, and `ticket`, and `step` and `variant` where its `change.created` names them;
    - once recorded: `account` and `agent`, where it names one, of its `change.recorded`; `files`; `overwrites` and `sources` where it names them; and `reason`, with its `text` and the `replaces` and `adds-to` its event names, where it names a reason;
    - `added`: each accepted `reason.added`, with its `account`, `agent` where it names one, `text`, and the `replaces`, `adds-to`, and `sources` it names, in the order of their positions.

    Which later changes overwrite it and where it is cited are computed, never stored.

## Codes

| Code                | Meaning                                                                 |
| ------------------- | ----------------------------------------------------------------------- |
| `change-recorded`   | A change is recorded a second time                                      |
| `change-unrecorded` | A reason is added to a change that was not recorded                     |
| `file-repeated`     | A change names the same file twice                                      |
| `mark-invalid`      | A reason marks a change its change did not overwrite, or marks it twice |
