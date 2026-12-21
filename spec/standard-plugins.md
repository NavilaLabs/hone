# Standard plugins

Level: Node for the rules; Full for the check `api`. Manifest: `schemas/packages/hone/core/manifest.yaml`. Test cases: `schemas/tests/rules/` and `schemas/tests/checks/` ([conformance](conformance.md)).

This chapter defines the plugins of the package `hone/core`: their names, the slots they fill, their parameters, their behaviour, and their codes. Plugins, packages, and the contract of a rule are defined in [plugins](plugins.md), the slots of the workflow in [workflow](workflow.md), the slot `fields` in [tickets](tickets.md), the slot `template` in [documents](documents.md), approvals, threads, and questions in [discussion](discussion.md), sources in [sources](sources.md), the slot `change` and the changes of a step in [changes](changes.md).

## The package

1. `hone/core` is a package ([plugins](plugins.md)) whose manifest is `schemas/packages/hone/core/manifest.yaml`. Its names, plugins, parameter schemas with their defaults and directions, and the roles it suggests are normative; its `fuel` and `memory` are provisional until its modules are built, and its version and hash follow from the package as published.
2. Every plugin of `hone/core` is a rule, except `api`, a check over a working copy. A rule reads only what the query returns ([plugins](plugins.md), rule 24) and the input of its call, so every node reaches the same verdict.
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
   | `reasons`   | the slot `change`                                                        |
   | `documents` | a step's `checks.before-start` or `checks.before-complete`, with a label |
   | `bound`     | a step's `checks.before-start` or `checks.before-complete`, with a label |
   | `api`       | a step's `checks.before-start` or `checks.before-complete`, with a label |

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
    - `veto`, a boolean, with the direction `true`, and the default `false`;
    - `code`, a boolean, with the direction `true`, and the default `false`.
24. For each document of the step ([discussion](discussion.md), rule 4), the **counted accounts** are those whose approval counts ([discussion](discussion.md), rule 2), where `role` is set only accounts that hold that role in the project at the position of the judged event ([tenancy](tenancy.md)), and where `others` is `true` not the account that drafted the document. A document with fewer than `min` counted accounts holds the event up (`approvals-missing`). Where `veto` is `true`, a document for which an account that would count under `role` and `others` has a standing request for changes holds the event up too (`changes-requested`). A step without documents is not held up.
25. Where `code` is `true`, the code of the working copy the judged event names needs approvals too. The event MUST name a working-copy hash (`working-copy-missing`). An account's **decision** on the code is its latest accepted `code.reviewed` in the ticket's scope before the event that names the judged event's step or no step ([discussion](discussion.md)). The counted accounts are those whose decision is `approved` for that working-copy hash, where `role` is set only accounts that hold that role as in rule 24, and where `others` is `true` no account of a change of the ticket ([changes](changes.md)). Fewer than `min` counted accounts hold the event up (`approvals-missing`). Where `veto` is `true`, an account that would count under `role` and `others` and whose decision is `changes-requested` for that hash holds it up too (`changes-requested`).
26. It reports the findings of each document, with the document's ID as the object, in the order of the documents' IDs by their bytes, and for one document `approvals-missing` before `changes-requested`; then those of the code, without an object, in the same order, or `working-copy-missing` in their place.

## `threads`

27. `threads` is a check of a step, as `approvals` is (rule 22). The threads it considers ([discussion](discussion.md)) are those of the ticket's scope that name no step or name the judged event's step, those of the scopes of the documents of the step ([discussion](discussion.md), rule 4), those of the scopes of the changes of the step ([changes](changes.md), rule 15), and those of the scopes of the questions that arose in the ticket.
28. Its parameter `answered` is a boolean, with the direction `true`, and the default `false`.
29. Each considered thread that is blocking and open holds the event up (`thread-blocking`). Where `answered` is `true`, each considered thread that is blocking, resolved, and not answered holds it up too (`thread-unanswered`). Whether a thread is outdated does not matter.
30. It reports one finding per thread, with the thread's ID as the object, in the order of the positions of the threads' `thread.opened` events.

## `answered`

31. `answered` is a check of a step, as `approvals` is (rule 22), and has no parameters.
32. Each question that arose in the ticket, is submitted, and is open ([discussion](discussion.md), rule 20), and whose draft names the judged event's step or no step, holds the event up (`question-open`). It reports one finding per question, with the question's ID as the object, in the order of their numbers.

## `sourced`

33. `sourced` is a check of a step, as `approvals` is (rule 22).
34. Its parameters:
    - `kinds`, a non-empty list of document kind names, with the direction `add`, and REQUIRED;
    - `min`, an integer of at least 1, with the direction `higher`, and the default 1.
35. Each document of the step ([discussion](discussion.md), rule 4) whose kind is an entry of `kinds` and that has fewer than `min` sources ([documents](documents.md), rule 9) holds the event up (`sources-missing`). It reports one finding per document, with the document's ID as the object, in the order of the documents' IDs by their bytes.

## `reasons`

36. `reasons` judges `change.recorded` in the slot `change` ([changes](changes.md), rule 13), at the position before the event.
37. Its parameters:
    - `agents`, a boolean, with the direction `true`, and the default `false`: whether a change of an agent needs a reason;
    - `people`, a boolean, with the direction `true`, and the default `false`: whether a change of a person needs a reason;
    - `mark`, a boolean, with the direction `true`, and the default `false`: whether the reason marks the changes it overwrote.
38. A change is a change of an agent when its event names an agent ([identity](identity.md), rule 22), and a change of a person otherwise. Where it needs a reason and names none, it is rejected (`reason-missing`).
39. Where `mark` is `true` and the change names a reason, each entry of `overwrites` whose `change.recorded` the plugin reads accepted and that has a reason before the event, its own or an accepted `reason.added`, MUST be an entry of `replaces` or `adds-to` (`mark-missing`, with that change's ID as the object). A change without a reason needs no mark.
40. It reports `reason-missing`, then the findings of `mark-missing` in the order of `overwrites`.

## `documents`

41. `documents` is a check of a step, as `approvals` is (rule 22).
42. Its parameters:
    - `kind`, a document kind name, fixed, and REQUIRED;
    - `statuses`, a non-empty list of status names, with the direction `subset`, and absent by default;
    - `min`, an integer of at least 1, with the direction `higher`, and the default 1.
43. It counts the documents of the step ([discussion](discussion.md), rule 4) of the kind `kind`, where `statuses` is set only those whose status at the position before the event is an entry of it. Fewer than `min` hold the event up (`document-missing`, one finding).

## `bound`

44. `bound` is a check of a step, as `approvals` is (rule 22).
45. Its parameters:
    - `anchored`, a document kind name, fixed, and REQUIRED: the kind whose anchors are watched, such as `module`;
    - `binding`, a document kind name, fixed, and REQUIRED: the kind of the documents that must bind them, such as `adr`;
    - `api`, a boolean, with the direction `false`, and the default `false`.
46. The **changed files** it considers:
    - where `api` is `false`, the files, each a path with its repository, of the changes of the step ([changes](changes.md), rule 15);
    - where `api` is `true`, the judged event MUST name a working-copy hash (`working-copy-missing`), and an accepted `check.recorded` in the scope of the ticket's project before the event MUST name the plugin `hone/core/api`, that hash, and no finding (`check-missing`). The changed files are the entries of its facts `api-changed` and `api-unchecked`, each a path without a repository; of several such results, the latest counts.
47. An anchor ([tickets](tickets.md), rule 28) **hits** a changed file when both name the same repository or neither names one, and: a `path` anchor names the file's path or one of its leading paths, compared by whole parts; a `glob` anchor matches the file's path, where `*` matches any characters within one part, `**` any number of whole parts, `?` one character within a part, and every other character itself; a `path` anchor with a `symbol` names the file's path.
48. A document of the kind `anchored` is **hit** when it is a submitted document of the project that is not deleted and an anchor of its field `anchors`, in its content at the position before the event ([documents](documents.md), rule 9), hits a changed file. Each hit document MUST be named in the statement link `affects` of a document of the kind `binding` that binds at that position ([documents](documents.md), rule 15) (`binding-missing`, with the hit document's ID as the object).
49. It reports one finding per hit document, in the order of the documents' IDs by their bytes.

## `api`

50. `api` is a check over a working copy ([plugins](plugins.md), rules 29 to 36) and has no parameters. It needs a base: called without one, it reports `base-missing` and no facts.
51. The files that **differ** are the paths that only one of the working copy and the base holds, or whose bytes differ between them. For each, it asks the language plugins for the public API of the file in the working copy and in the base, where it exists there ([plugins](plugins.md), rule 40); a file that a tree lacks has an empty public API.
52. A file for which a result is `unparsable` is a finding (`unparsable`, whose message names the path). Otherwise, a file for which a result is `unsupported` is **unchecked**, and a file whose two public APIs are not the same ([plugins](plugins.md), rule 41) is **changed**.
53. Its facts are `api-changed` and `api-unchecked`, the lists of the changed and the unchecked files, each sorted by the bytes of the paths. It reports the findings in the same order.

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
| `approvals-missing` | A document or the code has fewer counted approvals than required  |
| `changes-requested` | A counted account requests changes to a document or the code      |
| `thread-blocking`   | A blocking thread is open                                         |
| `thread-unanswered` | A blocking thread was resolved without being answered             |
| `question-open`     | A question that arose in the ticket for the step is not answered  |
| `sources-missing`   | A document of the step has fewer sources than required            |
| `mark-missing`      | A reason leaves an overwritten change with a reason unmarked      |
| `document-missing`  | A step has fewer documents of a kind with the statuses than `min` |
| `binding-missing`   | Changed code hits a document that no binding document affects     |
| `base-missing`      | The check `api` was called without a base                         |
| `unparsable`        | A language plugin cannot parse a file that differs                |
