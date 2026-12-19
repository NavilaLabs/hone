# Tickets

Level: Reader for the formats and the state; Node for judging ticket events. Schemas: `schemas/events/ticket.*`, `link.*`, `time.*`, and `context.*` (`.schema.json`), the parts `fields`, `statuses`, and `priorities` of `schemas/config/layer.schema.json` and `resolved.schema.json`, and `schemas/state/ticket.schema.json`. Test cases: `schemas/tests/payloads/` and `schemas/tests/state/` ([conformance](conformance.md)).

This chapter defines tickets: drafts and submitting, fields and their configuration, statuses and priorities, links between objects, moving a ticket to another project, time entries, observed context, and the state of a ticket. Steps and profiles are defined in [workflow](workflow.md), numbers and scopes in [history](history.md), the ticket's configuration in [configuration](configuration.md).

## Drafts and submitting

1. A ticket begins as a **draft**. `ticket.drafted`, in the project's scope, names the ticket's ID and creates its scope `project/<project>/ticket/<ticket>` ([history](history.md)). It needs `ticket.create` on the project.
2. `ticket.submitted`, in the project's scope, submits a draft. It is the ticket's **number record**: the ticket's number follows from it ([history](history.md)). It needs `ticket.create` on the project. It MUST name a ticket of the project whose draft was accepted (`object-unknown`) and that is not submitted yet (`ticket-submitted`). The ticket MUST have a title (`title-missing`). It is judged by the ticket's configuration: without a snapshot it is rejected with `configuration-missing` ([configuration](configuration.md)), and the plugin of the slot `fields` judges every field of the ticket (rule 16). It names the ticket's profile, judged by the slot `select` ([workflow](workflow.md)).
3. Creating a ticket directly is `ticket.drafted`, the first `ticket.configured`, the ticket's first fields, and `ticket.submitted`, written one after another. A draft that is never submitted takes no number; it is removed with `scope.deleted` ([history](history.md)).
4. A draft is readable by everyone who may read its project ([tenancy](tenancy.md)). Comments and questions about it are written as about any ticket.

## Fields

5. A ticket has these **standard fields**:

   | Field         | Value                                                                                     |
   | ------------- | ----------------------------------------------------------------------------------------- |
   | `title`       | One line of text: a non-empty string without a line break                                 |
   | `description` | Markdown, edited live with `text.edited` ([documents](documents.md))                      |
   | `status`      | The name of a status of the ticket's configuration (rule 12)                              |
   | `priority`    | The name of a priority of the ticket's configuration (rule 13)                            |
   | `responsible` | The accounts responsible for the ticket as a whole: a non-empty list of unique IDs        |
   | `due`         | A date ([data](data.md))                                                                  |
   | `estimate`    | A duration in minutes ([data](data.md))                                                   |
   | `external`    | References to tickets in other systems: a non-empty list of `{ system, key, url }`        |
   | `profile`     | The profile the ticket follows; set and switched by the events of [workflow](workflow.md) |

   In `external`, `system` is a name such as `jira`, `key` the ticket's key in that system as text, and `url` an absolute URI. Every standard field except `profile` and `description` is set with `ticket.updated`; every one except `title` and `profile` is OPTIONAL until a layer makes it required (rule 9).

6. **Custom fields** are defined by layers in the configuration's `fields` (rule 8). A custom field's name MUST NOT be the name of a standard field.
7. `ticket.updated`, in the ticket's scope, changes fields: `set` maps field names to their new values, and `clear` lists the names of fields that become empty. At least one of them is present, and a name MUST NOT appear in both (`field-twice`). `title`, `description`, and `profile` cannot be cleared. A list value is always replaced whole. The event needs `ticket.edit` on the project; the account that drafted a ticket may update it while it is a draft without that right.
   - Updates of a draft are not judged by its configuration.
   - An update of a submitted ticket that only sets `title` is not judged by its configuration.
   - Every other update of a submitted ticket is judged by its configuration (`configuration-missing`), and the plugin of `fields` judges it (rule 16).

## Configuration of fields

8. `fields` in a layer's configuration maps a field name to its **definition**. Lower layers add definitions; inside a definition from above, they may change only the values marked with `tighten` (`schemas/config/layer.schema.json`). A definition of a custom field has:
   - `title`: what people see; fixed.
   - `type`: one of `text`, `number`, `boolean`, `date`, `account`, `ticket`, `document`, `url`, `choice`, `choices`; fixed.
   - `multiple`: for `account`, `ticket`, `document`, and `url` only, whether the value is a non-empty list of unique values; fixed, default `false`.
   - `options`: for `choice` and `choices` only, REQUIRED, a map from a name to `{ title }`. Lower layers add options; a title is fixed.
   - `required`: see rule 9.

   A definition of a standard field holds only `required`; its type is fixed by rule 5. `title` and `profile` have no definition, because a ticket always has a title and its profile is defined in [workflow](workflow.md).

9. `required` says from when a field must have a value:
   - `submitted`, a boolean marked `tighten: true`, default `false`: from the ticket's submission on.
   - `before`, a list of step names marked `tighten: add`, default empty: before any of these steps completes.

   A lower layer thereby makes a field required, or required from an earlier point, and never later.

10. The value of a custom field, by its type:

    | Type       | Value                                                    |
    | ---------- | -------------------------------------------------------- |
    | `text`     | A non-empty string                                       |
    | `number`   | An integer of the data model ([data](data.md))           |
    | `boolean`  | `true` or `false`                                        |
    | `date`     | A date                                                   |
    | `account`  | The ID of an account of the tenant                       |
    | `ticket`   | The ID of a ticket                                       |
    | `document` | The ID of a document                                     |
    | `url`      | An absolute URI (RFC 3986)                               |
    | `choice`   | The name of one option of the field                      |
    | `choices`  | A non-empty list of unique names of options of the field |

    With `multiple`, the value is a non-empty list of unique values of the type. A ticket or document named in a field is shown, never checked ([history](history.md)).

11. Fields are what profile selection reads ([workflow](workflow.md)). There are no other attributes.

## Statuses and priorities

12. `statuses` maps a status name to `{ title, rank }`: `title` is what people see, `rank` an integer used only for sorting. Ranks MAY repeat, for statuses that are distinct but equally far along. Lower layers add statuses; a title and a rank are fixed. The status is a free field: nothing in the protocol derives it from the steps or asks whether a ticket is finished.
13. `priorities` has the same shape as `statuses`. The order of the priorities follows from their ranks; a lower layer adds a priority between two from above by its rank.
14. The resolved configuration holds `fields`, `statuses`, and `priorities`, each the empty object when no layer defines any.

## Judging fields

15. The **values** of a ticket's fields at a position follow from its accepted `ticket.updated` events in the order of their positions, its description from its `text.edited` events ([documents](documents.md)).
16. The slot `fields` ([plugins](plugins.md)) judges `ticket.submitted`, every `ticket.updated` that rule 7 judges by the configuration, and every statement that a step is done ([workflow](workflow.md)). The standard plugin of `hone/core` ([standard plugins](standard-plugins.md)) applies, against the ticket's configuration:
    - every value set is a value of its field (rules 5 and 10); a status or a priority is a name of the configuration; a field without a definition other than a standard field is unknown (`field-unknown`), any other mismatch is `field-invalid`, and an `account` value or a `responsible` entry that names no account of the tenant is `field-invalid`;
    - at `ticket.submitted`, every field whose `required.submitted` is `true` has a value (`field-missing`);
    - an update of a submitted ticket MUST NOT clear a field whose `required.submitted` is `true` (`field-missing`);
    - a statement that a step is done needs a value for every field whose `required.submitted` is `true` and for every field whose `required.before` names the step (`field-missing`).

## Links

17. A **link** goes from a source object to a target: `link.added` adds it, `link.removed` removes it. Both are written in the scope of the source object, which is thereby the source, and name the link type and the target's ID, or for the type `code` an anchor ([documents](documents.md)). Only the forward direction is stored; the reverse is computed. A link is identified by its source, type, and target: adding one that exists is rejected (`link-exists`), removing one that does not is rejected (`link-unknown`), and a link from an object to itself is rejected (`link-self`).
18. The link types of these events are the **navigation links**: `parent`, `blocks`, `duplicates`, and `relates`, and the extensions `x-<name>`. `parent`, `blocks`, and `duplicates` are **ticket relations**: their source MUST be a ticket (`link-type-invalid`) and their target is a ticket. The links that carry a document's statement are part of its content ([documents](documents.md)), and further navigation links are defined there.
19. A link stores only the target's ID, so it stays valid when the target moves. A target in another project of the tenant is shown, never checked, except in a project the source's project reads ([configuration](configuration.md)); whoever may not read the target sees only that a linked object exists. A link is data: whether `blocks` holds anything up is a check a layer switches on, such as `hone/core/unblocked` ([standard plugins](standard-plugins.md)).
20. Adding and removing a link of a ticket needs `ticket.edit` on the project; the chapter of every other source object names its right. Links are not judged by the ticket's configuration.

## Moving a ticket

21. Moving a submitted ticket to another project of the tenant writes two events:
    - `ticket.moved`, in the scope of the ticket's project, names the ticket, the target project, and a REQUIRED reason. It needs `ticket.move` on the project. A draft cannot be moved (`ticket-draft`); the target MUST be another project of the tenant (`project-invalid`).
    - `ticket.arrived`, in the scope of the target project, names the ticket, the project it comes from, and the questions that arose in it, in an order of the mover's choice. It needs `ticket.create` on the target project. It is the number record of the ticket and of each of the listed questions in the target project, in that order ([history](history.md)). It creates the ticket's scope in the target project, in which the ticket's later events are written.

    Both are events of weight and are not judged by the ticket's configuration.

22. Where the target project reads the project the ticket comes from ([configuration](configuration.md)), `ticket.arrived` MUST follow an accepted `ticket.moved` of the same ticket to the target, with no other `ticket.arrived` of the ticket between them, and its questions MUST be exactly the questions that arose in the ticket at the position of `ticket.moved` (`move-missing`). Elsewhere the store checks the same before it completes the move.
23. The move **completes** at the position of an accepted `ticket.arrived` that follows an accepted `ticket.moved` of the same ticket to that project, as rule 22 describes. From then on, the store moves the events of the ticket and of the listed questions to the target ([history](history.md)). The ticket keeps its ID, its snapshot, its additions, and its exceptions, and has the number of its arrival record. Its old number and the old numbers of its questions are never given again.
24. A move that does not complete stays visible: a ticket whose `ticket.moved` counts but whose move did not complete is **leaving**, and an accepted `ticket.arrived` whose move did not complete is an **arrival** without a ticket. hone never repairs either silently; a later `ticket.arrived` or `scope.deleted` settles them.

## Time

25. `time.recorded`, in the ticket's scope, records a **time entry**: its ID, the account the time is for, the day, the minutes (at least 1), and OPTIONALLY the name of the step. `time.removed` removes an entry; the entry MUST exist and not be removed (`entry-unknown`). A correction is a removal and a new entry. Both events need `time.record` on the project and are not judged by the ticket's configuration; a step name is shown, never checked.
26. Sums per ticket, per step, or per account are computed, never stored.

## Observed context

27. `context.observed`, in the ticket's scope, records an **observed context** entry: its ID, the code the ticket will likely touch, either a module document's ID or an anchor (rule 28), and OPTIONALLY `source`: a source ([sources](sources.md)), such as the session it was observed in, judged as that chapter defines. Without a source, the event's account is the source.
28. An **anchor** names code in a repository: a `path`, a `glob`, or a `path` with a `symbol`, OPTIONALLY with the name of a `repository`. Paths use `/` and are relative to the repository's root: no part is empty, `.`, or `..`, none holds a backslash or a control character, and the first is not a drive letter such as `C:`. An implementation that opens a path of an anchor MUST still resolve it and check that it stays below the repository's root; which repository location a name means is bound on the device.
29. `context.confirmed` confirms an entry; an event naming an agent MUST NOT confirm (`agent-not-allowed`), and the account MUST be a person (`person-required`). `context.removed` removes an entry. Both need an entry that exists and is not removed (`entry-unknown`).
30. The three events need `ticket.edit` on the project and are not judged by the ticket's configuration. Observed context is context, not input: no rule of the protocol reads it.

## Entries

31. A time entry and an observed context entry have an ID ([data](data.md)). An event that records an entry with an ID already recorded MUST be rejected (`entry-taken`).

## State

32. The **state** of a ticket at a position is computed from the accepted events of its scope and of its project's scope up to that position, and matches `schemas/state/ticket.schema.json`:
    - `ticket` and `project`, its ID and the project it is in;
    - `stage`: `draft`, `submitted`, `leaving` (rule 24), or `arrived`, for an arrival without a ticket;
    - `number`, from the ticket's number record, absent for a draft;
    - `fields`, the values of rule 15 that are not empty, `description` included when it is not empty;
    - `links`, the links of the ticket as `{ type, target }`, sorted by type and then by target;
    - `time`, the time entries not removed, in the order of their positions;
    - `context`, the observed context entries not removed, in the order of their positions, each with the `account` that recorded it, its `source` where it names one, and `confirmed` set once a `context.confirmed` names it.

    Steps, comments, and questions of a ticket are part of the state of their own chapters.

## Codes

| Code                | Meaning                                                                                                             |
| ------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `ticket-submitted`  | `ticket.submitted` names a ticket that is already submitted                                                         |
| `title-missing`     | A ticket is submitted without a title                                                                               |
| `field-twice`       | A field is named in both `set` and `clear`                                                                          |
| `field-unknown`     | A field has no definition in the ticket's configuration                                                             |
| `field-invalid`     | A value does not match its field                                                                                    |
| `field-missing`     | A required field has no value where the configuration requires it                                                   |
| `link-exists`       | A link is added that exists                                                                                         |
| `link-unknown`      | A link is removed that does not exist                                                                               |
| `link-self`         | A link from an object to itself                                                                                     |
| `link-type-invalid` | A ticket relation from an object that is not a ticket                                                               |
| `ticket-draft`      | An event that needs a submitted ticket is written for a draft                                                       |
| `project-invalid`   | A move names the ticket's own project or no project of the tenant                                                   |
| `move-missing`      | An arrival of a ticket, layer, or project without a matching move, where the arriving side reads the side it leaves |
| `entry-unknown`     | An entry is removed or confirmed that does not exist or is removed                                                  |
| `entry-taken`       | An entry is recorded with an ID already recorded                                                                    |
| `person-required`   | An event that only a person may write is written by a bot                                                           |
