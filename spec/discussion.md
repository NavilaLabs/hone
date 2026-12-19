# Discussion

Level: Reader for the formats and the state; Node for judging the events of this chapter. Schemas: `schemas/events/document.reviewed`, `code.reviewed`, `thread.*`, and `question.*` (`.schema.json`), `Holder` of `schemas/common.schema.json`, `schemas/state/thread.schema.json`, `schemas/state/question.schema.json`, and the part `approvals` of `schemas/state/document.schema.json`. Test cases: `schemas/tests/payloads/` and `schemas/tests/state/` ([conformance](conformance.md)).

This chapter defines approvals of documents and of code, comment threads, mentions, and questions. Documents and their content hash are defined in [documents](documents.md), steps, rounds, and variants in [workflow](workflow.md), the plugins that let approvals, threads, and questions hold up a step in [standard plugins](standard-plugins.md).

## Approvals

1. `document.reviewed`, in the document's scope, records an **approval**: `hash`, the content hash of the document the account judged, and `decision`, `approved` or `changes-requested`. It needs `document.approve` on the project and is an event of weight ([identity](identity.md)). The document MUST be submitted (`document-draft`). `hash` MUST be its content hash at the event's position ([documents](documents.md), rules 12 and 29) (`hash-mismatch`); a document stored in the repository without known content cannot be approved. It is not judged by the configuration.
2. An account's **decision** on a document at a position is its latest accepted `document.reviewed` of the document before that position. An approval **counts** at a position when it is its account's decision, its decision is `approved`, and its hash is the document's content hash at that position. A request for changes **stands** under the same conditions with the decision `changes-requested`. Every other approval stays in the history and counts for nothing, so each account counts once, with its last decision.
3. A variant is approved by choosing it ([workflow](workflow.md), rule 26). **Code** is approved by its working-copy hash ([plugins](plugins.md), rule 29): `code.reviewed`, in the ticket's scope, records an approval of the code of a working copy: `working-copy`, its hash, `decision`, `approved` or `changes-requested`, and OPTIONALLY `step`, a step of the ticket's configuration (`step-unknown`), so the ticket MUST be submitted (`ticket-draft`). It needs `code.approve` on the project and is an event of weight ([identity](identity.md)). It is not judged by the configuration otherwise; hone holds no files, so the hash is not checked. Which approvals of code count is decided by the check `hone/core/approvals` ([standard plugins](standard-plugins.md)).
4. The **documents of a step** S of a ticket T at a position are the documents of T's project that are submitted and not deleted at that position, whose kind is an entry of S's `inputs` or `outputs` in T's configuration ([workflow](workflow.md), rule 1), and whose draft names T or to which T has a navigation link at that position ([tickets](tickets.md), rule 17). A document whose draft names a variant that is rejected at that position is not one of them.
5. A step whose latest round closed by a completion ([workflow](workflow.md), rule 18) has **changed since completion** at a position when a document of the step at the position of the completion has, at the later position, another content hash than at the position of the completion, or when a change whose `change.created` names the step was recorded after the completion ([changes](changes.md)). This is computed, never stored. A layer makes such a step hold up the steps after it with the parameter `current` of the done rule ([standard plugins](standard-plugins.md)).

## Comment threads

6. A **comment thread** belongs to the object in whose scope it is written: a ticket, a document, a question, a session, or a change ([history](history.md), rule 14). Its events are written in that scope and name the thread's ID as `thread`. They need `comment.write` on the project and are not judged by the configuration, except that a thread anchored to a step needs the ticket's configuration (rule 7).
7. `thread.opened` opens a thread. It names the thread's ID, which MUST NOT be the ID of a thread of the scope (`entry-taken`), its `text`, OPTIONALLY `kind`, a name of the writer's choice that no rule checks (`hone/standard` suggests `question`, `concern`, `suggestion`, and `note`), and OPTIONALLY `blocking`, `true` or `false`, default `false`. What it is anchored to follows from its scope and these members:
   - In a ticket's scope without `code`: without `step` and `quote`, the ticket. With `step`: a step of the ticket, which MUST be a step of the ticket's configuration (`step-unknown`), so the ticket MUST be submitted (`ticket-draft`). With `quote`: a passage of the ticket's description.
   - In a document's scope, with `hash`, the document's content hash at the event's position (`hash-mismatch`), as rule 1 states it: the document, or with `quote`, a passage of its body.
   - In a question's scope, without any of them: the question.
   - In a session's scope, without any of them: the session ([agents](agents.md)).
   - In a change's scope, without any of them: the change. With `quote`: a passage of the `after` of a piece of the change ([changes](changes.md), rule 5), so the change MUST be recorded (`change-unrecorded`).
   - In a ticket's scope, with `code` and `hash`, OPTIONALLY `repository` and `quote`, and without `step`: code, as the source `code` names it ([changes](changes.md), rule 17). hone holds no files, so neither the code nor its quote is checked.

   Any other combination is rejected (`anchor-invalid`), and so is a `quote` that the text it names, normalized as [documents](documents.md), rule 12, normalizes a body, does not contain normalized the same way (`anchor-invalid`); for a change, the text is the `after` of each of its pieces, and one of them MUST contain the quote.

8. `thread.answered` adds a `text` to a thread. `thread.resolved` resolves a thread and `thread.reopened` reopens it, each OPTIONALLY with a `text`. Each names a thread opened in the same scope (`entry-unknown`). Only an open thread is resolved (`thread-resolved`), only a resolved one reopened (`thread-open`). An answer does not change whether a thread is open.
9. A thread is **open** from its opening until it is resolved, and again from a reopening. It is **answered** when an account other than the one that opened it wrote a text in it, in an answer, a resolution, or a reopening; resolving without a text does not answer it. Both are computed.
10. A thread anchored to a document without `quote` is **outdated** at a position when the document's content hash at that position differs from its `hash`. A thread with `quote` is outdated when the text it names, normalized, no longer contains the quote, normalized; its `hash` only records the version it was written on. Other threads are never outdated. An outdated thread stays as it is, open or resolved; it is resolved only by `thread.resolved`. Whether a thread is outdated is computed, never stored.

## Mentions

11. A **mention** is the text `hone:` followed by an ID in the form of [data](data.md), rule 12, in a text: the text of a thread, a ticket's description, a document's body, and the text, assumption, and answer of a question. The text stores the ID; how a product shows it and how a person types it is the product's business.
12. Where an object is mentioned at a position follows from the texts at that position, for an edited text the text as its edits leave it ([documents](documents.md), rule 17); it is computed, never stored. A mention is not checked: one that names no object the reader can see is shown as such.

## Questions

13. `question.drafted`, in the project's scope, names the question's ID, its `text`, and OPTIONALLY the `ticket` it arose in, which MUST be a ticket of the project (`object-unknown`), with a ticket OPTIONALLY the `step`, OPTIONALLY the `assumption` that work follows until the answer comes, and OPTIONALLY `comment`, the ID of the event of a thread text the question was turned from, which is shown, never checked. It creates the scope `project/<project>/question/<question>` ([history](history.md)) and needs `question.ask` on the project. The account and the agent of the draft are who **asked** the question. A question without a ticket belongs to the project-wide list of questions.
14. A **holder** says who must answer: `{ "account": … }`, an account; `{ "role": … }`, every account that holds the role in the project ([tenancy](tenancy.md)); or `{ "list": true }`, every account. A holder is not checked against members or roles, as an assignment is not ([workflow](workflow.md), rule 14).
15. `question.submitted`, in the project's scope, submits a draft and is the question's **number record** ([history](history.md)). It names the question and OPTIONALLY its holder; without one, the submitting account holds it. It needs `question.ask` on the project and MUST NOT name an agent (`agent-not-allowed`). It MUST name a question of the project whose draft was accepted (`object-unknown`) and that is not submitted yet (`question-submitted`). Where the draft names a step, it MUST be a step of the ticket's configuration at the event's position (`step-unknown`); a draft ticket has none.
16. `question.moved`, in the question's scope, names the new `holder`. It needs `question.move` on the project and MUST NOT name an agent (`agent-not-allowed`). The question MUST be submitted (`question-draft`), and the holder MUST differ from its holder (`holder-same`), compared as data.
17. An account **holds** a question at a position when the question's holder is that account, a role the account holds in the project at that position, or the list.
18. `question.updated`, in the question's scope, changes a question: `set` maps `text`, `assumption`, or `priority` to its new value, and `clear` lists `assumption` or `priority`; a name MUST NOT appear in both (`field-twice`). It needs `question.ask` on the project. Only the account that asked the question changes its text and its assumption (`not-asker`). Only an account that holds a submitted question changes its priority (`question-draft`, `not-holder`), and the priority MUST be a priority of the ticket's configuration, or, for a question without a ticket, of the configuration of the project ([documents](documents.md), rule 5) (`priority-unknown`); a question whose ticket has no configuration cannot get one (`configuration-missing`).
19. The **priority** of a question at a position is the priority set for it, otherwise the priority of its ticket at that position ([tickets](tickets.md)); a question without either has none. It is computed, never stored beyond what `question.updated` sets.
20. `question.answered`, in the question's scope, answers a question: `text`, `differs`, `true` when the answer differs from the question's assumption, and OPTIONALLY `sources`, judged as [sources](sources.md) defines. It needs `question.ask` on the project. The question MUST be submitted (`question-draft`), and the account MUST hold it (`not-holder`). A later answer replaces an earlier one, with its `differs`. A submitted question is **open** until it has an answer.
21. Whoever answers judges `differs`; hone cannot judge it from text. An answer that differs makes the question's step count as not settled until it completes again ([workflow](workflow.md), rule 21). Whether an open question holds up work is a check a layer adds ([standard plugins](standard-plugins.md)).
22. The questions that **arose** in a ticket are those whose draft names it; they move with it ([tickets](tickets.md), rule 21). A question is discussed in threads of its own scope.

## State

23. The state of a document ([documents](documents.md), rule 34) also holds `approvals`, present once an account has a decision: a map from the ID of every account with a decision on the document to its `decision` and its `hash` (rule 2). Whether an approval counts is computed, never stored.
24. The **state** of a thread at a position is computed from the accepted events of its scope up to that position and matches `schemas/state/thread.schema.json`:
    - `thread` and `scope`, the scope it is written in;
    - `step`, `hash`, `quote`, `code`, `repository`, and `kind`, where its opening names them, and `blocking`;
    - `status`: `open` or `resolved`;
    - `texts`: every text written in it, each `{ account, text }`, in the order of their positions, the opening's first.

    Whether it is answered or outdated is computed, never stored.

25. The **state** of a question at a position is computed from the accepted events of its scope and of its project's scope up to that position and matches `schemas/state/question.schema.json`:
    - `question` and `project`;
    - `stage`: `draft` or `submitted`;
    - `number`, from its number record, absent for a draft;
    - `asked`: the `account` that asked it and, where its draft names one, the `agent`;
    - `ticket`, `step`, and `comment`, where its draft names them;
    - `text`, and `assumption` and `priority` where they have a value;
    - `holder`, absent for a draft;
    - `answer`, its latest answer as `{ account, text, differs }`, with its `sources` where it names any, absent while it has none.

    Its priority from the ticket, whether it is open, and where it is mentioned are computed, never stored.

## Codes

| Code                 | Meaning                                                                          |
| -------------------- | -------------------------------------------------------------------------------- |
| `anchor-invalid`     | A thread names members that anchor it to nothing, or a quote its text lacks      |
| `thread-resolved`    | A thread is resolved that is resolved                                            |
| `thread-open`        | A thread is reopened that is open                                                |
| `question-submitted` | `question.submitted` names a question that is already submitted                  |
| `question-draft`     | An event that needs a submitted question is written for a draft                  |
| `holder-same`        | A question is moved to the holder it has                                         |
| `not-holder`         | An account answers a question or sets its priority without holding it            |
| `not-asker`          | An account other than the one that asked changes a question's text or assumption |
| `priority-unknown`   | A priority that the question's configuration does not define                     |
