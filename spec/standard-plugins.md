# Standard plugins

Level: Node. Manifest: `schemas/packages/hone/core/manifest.yaml`. Test cases: `schemas/tests/rules/` ([conformance](conformance.md)).

This chapter defines the plugins of the package `hone/core`: their names, the slots they fill, their parameters, their behaviour, and their codes. Plugins, packages, and the contract of a rule are defined in [plugins](plugins.md), the slots of the workflow in [workflow](workflow.md), the slot `fields` in [tickets](tickets.md), the slot `template` in [documents](documents.md), approvals, threads, and questions in [discussion](discussion.md), sources in [sources](sources.md). The chapter of changes adds the standard plugins of its objects here as it is written.

## The package

1. `hone/core` is a package ([plugins](plugins.md)) whose manifest is `schemas/packages/hone/core/manifest.yaml`. Its names, plugins, parameter schemas with their defaults and directions, and the role it suggests are normative; its `fuel` and `memory` are provisional until its modules are built, and its version and hash follow from the package as published.
2. Every plugin of `hone/core` is a rule. It reads only what the query returns ([plugins](plugins.md), rule 24) and the input of its call, so every node reaches the same verdict.
3. The plugins and where a layer names them:

   | Plugin      | Named in                                                                 |
   | ----------- | ------------------------------------------------------------------------ |
   | `select`    | the slot `select`                                                        |
   | `next`      | the slot `next`                                                          |
   | `recorded`  | the slots `before-start` and `before-complete`                           |
   | `done`      | the slot `done`                                                          |
   | `variants`  | the slot `variants`                                                      |
   | `fields`    | the slot `fields`                                                        |
   | `template`  | the slot `template`                                                      |
   | `unblocked` | a step's `checks.before-start` or `checks.before-complete`, with a label |
   | `approvals` | a step's `checks.before-start` or `checks.before-complete`, with a label |
   | `threads`   | a step's `checks.before-start` or `checks.before-complete`, with a label |
   | `answered`  | a step's `checks.before-start` or `checks.before-complete`, with a label |
   | `sourced`   | a step's `checks.before-start` or `checks.before-complete`, with a label |

4. A plugin reports its findings in the order this chapter gives, and gives every finding the message of its own choice. Messages are not normative.

## `select`

5. `select` has no parameters. It judges `ticket.submitted` as [workflow](workflow.md), rules 6 and 10, define, with the code `profile-mismatch`.

## `next`

6. `next` has no parameters. It judges `step.started` as [workflow](workflow.md), rules 21 and 22, define. A step that is settled is rejected with `step-settled`; a step that waits for a required step before it is rejected with `step-waiting`.

## `recorded`

7. `recorded` judges the recorded result of a check of a step ([plugins](plugins.md), rule 36), in the slot `before-start` for a `step.started` and in the slot `before-complete` for a completing `step.stated`, with the codes `working-copy-missing` and `check-missing`. Called without a `check`, it accepts.
8. Its parameter `by` is a list of account IDs, with the direction `subset`, and absent by default. Where it is set, a recorded result counts only when the account of its `check.recorded` is an entry of `by`.

## `done`

9. `done` decides the result of a statement as [workflow](workflow.md), rule 23, defines. It never rejects.
10. Its parameter `min` is an integer of at least 1, with the direction `higher`, and the default 1. A statement with the outcome `done` completes the step only when, besides the condition of [workflow](workflow.md), rule 23, at least `min` distinct accounts have stated `done` in the round, the judged statement included. Only accepted statements count.
11. The parameters it gets are the step's `done` in the resolved configuration, which holds the parameters of the slot `done` with the step's own merged over them ([configuration](configuration.md), rule 14).
12. Its parameter `current` is a boolean, with the direction `true`, and the default `false`. `done` does not read it; where a step's `done` sets it, the step counts as settled only while it has not changed since completion ([workflow](workflow.md), rule 21), which `next` judges.

## `variants`

13. `variants` has no parameters. It judges a completing `step.stated` and `variant.chosen` as [workflow](workflow.md), rule 30, defines, with the codes `variant-choice-missing` and `reason-missing`.

## `fields`

14. `fields` has no parameters. It judges as [tickets](tickets.md), rule 16, defines, with the codes `field-unknown`, `field-invalid`, and `field-missing`. It reports one finding per field, in the order of the field names by their UTF-8 bytes.

## `template`

15. `template` has no parameters. It judges as [documents](documents.md), rule 33, defines, by the document's content at the position before the judged event ([documents](documents.md), rule 9).
16. The document's fields without `title` and `anchors` MUST be valid against the kind's `schema` (`fields-invalid`, one finding).
17. Where the kind's template is strict, it reads the body normalized ([documents](documents.md), rule 12), line by line:
    - A line that starts with three backticks or three tildes opens a **fence**; the next line that starts with the same three characters closes it. Lines from the opening to the closing line, both included, are inside the fence; a fence that is not closed reaches to the end.
    - A **heading** is a line outside a fence that is `#` or `##`, or starts with `# ` or `## `. The heading of a section is the first line that equals `## ` followed by the section's title.
    - A section's **content** is the lines after its heading up to the next heading or the end. It is **filled** when one of these lines is not empty.

    Each required section, in the order of their ranks and then of their names, MUST have a heading (`section-missing`) and be filled (`section-empty`). The headings of the required sections that have one MUST stand in an order in which no section with a higher rank comes before one with a lower rank (`section-order`, one finding). Sections that are not required are not checked.

18. It reports `fields-invalid`, then the findings of the sections in the order of rule 17, then `section-order`.

## `unblocked`

19. `unblocked` is a check of a step ([plugins](plugins.md), rule 36): it judges the `step.started` or the completing `step.stated` of the step whose checks name it.
20. A ticket X **blocks** the judged event's ticket when, before the event, an accepted `link.added` of the type `blocks` in the scope of X names the ticket as its target, and no accepted `link.removed` of the same type and target in the scope of X follows it. Only tickets of the ticket's project are considered; a link from a ticket of another project is shown, never checked ([tickets](tickets.md), rule 19).
21. Its parameter `statuses` is a non-empty list of status names, with the direction `subset`, and REQUIRED. A ticket that blocks holds the event up, with the code `blocked` and the ID of that ticket as the object, unless its status at the position before the event ([tickets](tickets.md), rule 15) is an entry of `statuses`. It reports one finding per ticket that holds the event up, in the order of the positions of the `link.added` events.

## `approvals`

22. `approvals` is a check of a step ([plugins](plugins.md), rule 36): it judges the `step.started` or the completing `step.stated` of the step whose checks name it, at the position before the event.
23. Its parameters:
    - `min`, an integer of at least 1, with the direction `higher`, and the default 1;
    - `role`, a role name, fixed, and absent by default;
    - `others`, a boolean, with the direction `true`, and the default `false`;
    - `veto`, a boolean, with the direction `true`, and the default `false`.
24. For each document of the step ([discussion](discussion.md), rule 4), the **counted accounts** are those whose approval counts ([discussion](discussion.md), rule 2), where `role` is set only accounts that hold that role in the project at the position of the judged event ([tenancy](tenancy.md)), and where `others` is `true` not the account that drafted the document. A document with fewer than `min` counted accounts holds the event up (`approvals-missing`). Where `veto` is `true`, a document for which an account that would count under `role` and `others` has a standing request for changes holds the event up too (`changes-requested`). A step without documents is not held up.
25. It reports the findings of each document, with the document's ID as the object, in the order of the documents' IDs by their bytes, and for one document `approvals-missing` before `changes-requested`.

## `threads`

26. `threads` is a check of a step, as `approvals` is (rule 22). The threads it considers ([discussion](discussion.md)) are those of the ticket's scope that name no step or name the judged event's step, those of the scopes of the documents of the step ([discussion](discussion.md), rule 4), and those of the scopes of the questions that arose in the ticket.
27. Its parameter `answered` is a boolean, with the direction `true`, and the default `false`.
28. Each considered thread that is blocking and open holds the event up (`thread-blocking`). Where `answered` is `true`, each considered thread that is blocking, resolved, and not answered holds it up too (`thread-unanswered`). Whether a thread is outdated does not matter.
29. It reports one finding per thread, with the thread's ID as the object, in the order of the positions of the threads' `thread.opened` events.

## `answered`

30. `answered` is a check of a step, as `approvals` is (rule 22), and has no parameters.
31. Each question that arose in the ticket, is submitted, and is open ([discussion](discussion.md), rule 20), and whose draft names the judged event's step or no step, holds the event up (`question-open`). It reports one finding per question, with the question's ID as the object, in the order of their numbers.

## `sourced`

32. `sourced` is a check of a step, as `approvals` is (rule 22).
33. Its parameters:
    - `kinds`, a non-empty list of document kind names, with the direction `add`, and REQUIRED;
    - `min`, an integer of at least 1, with the direction `higher`, and the default 1.
34. Each document of the step ([discussion](discussion.md), rule 4) whose kind is an entry of `kinds` and that has fewer than `min` sources ([documents](documents.md), rule 9) holds the event up (`sources-missing`). It reports one finding per document, with the document's ID as the object, in the order of the documents' IDs by their bytes.

## Codes

The codes this chapter adds; the other codes of these plugins are defined in the chapters named above.

| Code                | Meaning                                                           |
| ------------------- | ----------------------------------------------------------------- |
| `step-settled`      | A step starts that is settled                                     |
| `step-waiting`      | A step starts before a required step that comes before it settled |
| `blocked`           | A ticket that blocks the ticket has none of the given statuses    |
| `fields-invalid`    | A document's fields do not match the schema of its kind           |
| `section-missing`   | A required section of a strict template has no heading            |
| `section-empty`     | A required section of a strict template is not filled             |
| `section-order`     | Required sections stand against the order of their ranks          |
| `approvals-missing` | A document of the step has fewer counted approvals than required  |
| `changes-requested` | A counted account requests changes to a document of the step      |
| `thread-blocking`   | A blocking thread is open                                         |
| `thread-unanswered` | A blocking thread was resolved without being answered             |
| `question-open`     | A question that arose in the ticket for the step is not answered  |
| `sources-missing`   | A document of the step has fewer sources than required            |
