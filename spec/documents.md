# Documents

Level: Reader for the formats, the content hash, and the state; Node for judging document events. Schemas: `schemas/events/document.*`, `documents.moved`, and `text.edited` (`.schema.json`), `DocumentFields` and `StatementLinks` of `schemas/common.schema.json`, the part `kinds` of `schemas/config/layer.schema.json` and `resolved.schema.json`, and `schemas/state/document.schema.json`. Test cases: `schemas/tests/payloads/`, `schemas/tests/state/`, and `schemas/tests/hash/` ([conformance](conformance.md)).

This chapter defines document kinds, the configuration that judges documents, drafts and submitting, the content of a document and its content hash, statuses and binding, editing text together, links and anchors, storage in the repository, and the state of a document. Numbers and scopes are defined in [history](history.md), links between tickets in [tickets](tickets.md), approvals and comment threads in [discussion](discussion.md), the plugin of the slot `template` in [standard plugins](standard-plugins.md).

## Document kinds

1. `kinds` in a layer's configuration maps the name of a **document kind** to its definition. The name `ticket` is not a kind. Lower layers add kinds; inside a kind from above, they may change only the values marked with `tighten` (`schemas/config/layer.schema.json`). A kind has:
   - `label`: the label of its documents' numbers, such as `ADR`; fixed.
   - `title`: what people see; fixed.
   - `lifecycle`: `decided` or `living`; fixed.
   - `statuses`: a map from a status name to `{ title, binding }`; lower layers add statuses, a title and `binding` are fixed. Default empty.
   - `schema`: a JSON Schema (2020-12) of the kind's own fields, the standard fields left out (rule 9), following the profile of [data](data.md), rule 22 (`schema-invalid`, [configuration](configuration.md)); fixed. Default empty, which allows every value.
   - `template`: `strict`, marked `tighten: true`, default `false`; `fields`, the values of its own fields a new document starts with, fixed, default empty; and `sections`, a map from a section name to `{ title, rank, required }`, which lower layers add to: `title` and `rank` are fixed, `required` is marked `tighten: true`, default `true`.
   - `storage`: `hone` or `repository`, default `hone`, and for `repository` the REQUIRED `path`, a glob of repository paths; both fixed.
2. A `decided` kind has at least one binding status; a resolved configuration that holds a `decided` kind without one does not match `schemas/config/resolved.schema.json` ([configuration](configuration.md), rule 14). A `living` kind has no binding status.
3. Two kinds of a configuration MUST NOT have the same `label` (`label-taken`). This is judged where [workflow](workflow.md), rule 9, judges consistency.
4. The kinds spec, decision, test plan, module, and research ([sources](sources.md)) are presets of `hone/standard`; the protocol knows none of them.

## The configuration of a document

5. A document belongs to its project, not to a ticket, and has no snapshot. An event of a document is judged by the **configuration of its project** at the event's position: the resolution of [configuration](configuration.md), rule 14, from the effective configurations of the layers of the project's path, without a personal layer. It is not frozen. A rule plugin that judges a document event gets this configuration as its configuration ([plugins](plugins.md)).

## Drafts and submitting

6. `document.drafted`, in the project's scope, creates a document and its scope `project/<project>/document/<document>` ([history](history.md)). It needs `document.create` on the project. The kind MUST be a kind of the configuration of the project (`kind-unknown`); nothing else of the configuration judges a draft. It OPTIONALLY names the ticket it is created in, which MUST be a ticket of the project (`object-unknown`), and, with a ticket, a variant of that ticket ([workflow](workflow.md)) (`entry-unknown`). The document is stored where its kind's `storage` says at that position.
7. `document.submitted`, in the project's scope, submits a draft. It is the document's **number record**: its number counts per project and the kind its draft names ([history](history.md)). It needs `document.create` on the project. It MUST name a document of the project whose draft was accepted (`object-unknown`) and that is not submitted yet (`document-submitted`). A document stored in hone MUST have a title (`title-missing`). Where the kind has statuses, the event MUST name one (`status-missing`), a status of the kind (`status-unknown`) that is not binding (`status-binding`); where it has none, the event MUST NOT name one (`status-unknown`). The plugin of `template` judges the submission of a document stored in hone (rule 33).
8. Creating a document directly is `document.drafted`, its first content, and `document.submitted`, written one after another. A draft is readable by everyone who may read its project ([tenancy](tenancy.md)); one that is never submitted takes no number and is removed with `scope.deleted` ([history](history.md)).

## Content

9. The **content** of a document is its fields, its statement links, its sources, and its body:
   - the **fields**: the standard fields `title`, one line of text, and `anchors`, a non-empty list of unique anchors ([tickets](tickets.md), rule 28), and the kind's own fields, each with a value of the data model ([data](data.md)); a kind's own field MUST NOT be named `title` or `anchors`;
   - the **statement links**: `supersedes`, the documents this one replaces; `affects`, the anchored documents, such as modules, this one deliberately binds; `verifies`, the documents whose criteria this one checks; each a list of target IDs;
   - the **sources**: what the document relies on, each once ([sources](sources.md));
   - the **body**: Markdown text.
10. `document.updated`, in the document's scope, changes fields, statement links, and sources: `set` maps field names to their new values, `clear` lists fields that become empty, `links` maps a statement link type to the list of targets that replaces its list, an empty list removing every link of its type, and `sources` is the list that replaces the document's sources, an empty list removing every source. Its sources are judged as [sources](sources.md) defines. `title` cannot be cleared, and a name MUST NOT appear in both `set` and `clear` (`field-twice`). A document MUST NOT name itself in a statement link (`link-self`). The event needs `document.edit` on the project; the account that drafted a document may update it while it is a draft without that right. It is not judged by the configuration. Targets are shown, never checked ([history](history.md), rule 16); a rule that relies on a statement link checks its target itself.
11. The body is changed only by `text.edited` (rules 16 to 23).
12. The **content hash** of a document identifies its content wherever it is stored. It is the hash ([data](data.md)) of the object `{ "fields": …, "links": …, "sources"?: …, "body": … }`:
    - `fields` holds the fields that have a value;
    - `links` holds each statement link type that has targets, its targets sorted by their bytes;
    - `sources` holds the sources sorted by the bytes of their canonical form ([data](data.md)), and is present only when the document has sources;
    - `body` is the body **normalized**, in this order: to Unicode normalization form NFC; every CR LF and every lone CR becomes LF; spaces and tabs at the end of every line are removed; every line break at the start and at the end is removed. A document without a body has the body `""`.

    Notation, line endings, and trailing whitespace therefore leave the hash unchanged; every change to a field, a statement link, a source, or the text changes it. The hash is never stored, because it follows from the content.

## Statuses and binding

13. `document.status-set`, in the document's scope, sets the status of a submitted document (`document-draft`). The status MUST be a status of its kind (`status-unknown`) and differ from its status (`status-same`). Setting a binding status needs `document.approve` on the project, any other status `document.edit`. It is an event of weight ([identity](identity.md)). The plugin of `template` judges it (rule 33).
14. A document is **bound** from its first accepted binding status on, also after a later status that is not binding. Only a document of a `decided` kind can be bound, because no other kind has binding statuses. A `document.updated` that sets or clears a field or changes a statement link or the sources of a bound document, and a `text.edited` of it, MUST be rejected (`document-bound`). A change of a bound document is a new document that supersedes it.
15. A document is **superseded** at a position when a document with a binding status at that position names it in `supersedes`, whatever its kind. A document **binds** at a position when its status is binding and it is not superseded. Both are computed, never stored; checks and agents rely only on documents that bind.

## Editing text

16. `text.edited` replaces a passage of a text: in the scope of a document, of its body; in the scope of a ticket, of its description ([tickets](tickets.md)). It needs `document.edit` or `ticket.edit` on the project; the account that drafted the object may edit it while it is a draft without that right. It is not judged by the configuration. A `text.edited` of a document stored in the repository MUST be rejected (`document-in-repository`).
17. A **text** is a sequence of characters, Unicode scalar values, each inserted by an accepted `text.edited`, or by the `documents.moved` that brought its document into hone (rule 31), and each either visible or deleted. The text at a position is its visible characters in the order of the sequence. Edits apply in the order of their positions.
18. An edit E names `base`, the position up to which its writer knew the edits of the text. The edits **known** to E are the accepted edits of the same text at positions up to `base`, the accepted edits of the same text that E's device wrote at positions after `base` and before E, and the move that brought the document into hone. Every other accepted edit of the same text before E is **unknown** to E. The **view** of E is the sequence of the characters inserted by known edits, each visible unless a known edit deleted it. `base` MUST be lower than E's position (`edit-invalid`).
19. E's passage is the characters of its view at the indices `from` to `to` − 1, counted from 0. `from` MUST NOT be greater than `to`, `to` MUST NOT be greater than the length of the view, and E MUST change something: a passage or a text that is not empty (`edit-invalid`).
20. E **conflicts** when a character of its passage was deleted by an unknown edit, or when a character inserted by an unknown edit stands in the sequence between the first and the last character of its passage. An insertion, with an empty passage, never conflicts. A conflicting edit MUST be rejected (`edit-conflict`). An edit of the same text that E's device wrote at a position after `base` and before E and that was rejected also rejects E (`edit-conflict`), because E was written on a text that includes it.
21. An accepted edit deletes the characters of its passage and inserts the characters of its `text`, in their order, directly after the character of its view at the index `to` − 1 in the sequence, or at the start of the sequence when `to` is 0. Of two insertions at the same place, the later one thereby stands before an earlier one it did not know.
22. A rejected edit stays visible with its text in the history ([history](history.md), rule 13). That is the second version of a passage two people changed: a person decides by writing a new edit.
23. The text is stored as written. Normalizing is part of the content hash only (rule 12).

## Links and anchors

24. A document stores only forward links; the reverse, such as "superseded by" or "verified by", is computed. Besides the statement links, which are content, a document has the navigation links of [tickets](tickets.md), rule 18, and these, added and removed with `link.added` and `link.removed`:
    - `depends-on`, from any object to an object it depends on;
    - `code`, from a document to code: the link names an anchor instead of a target. Its source MUST be a document (`link-type-invalid`). Two `code` links of a document are the same link when their anchors are equal as data.

    A link of a document needs `document.edit` on the project. Navigation links are not content: they may change on a bound document and on a document stored in the repository.

25. **Anchors** locate code ([tickets](tickets.md), rule 28). A document of any kind may name anchors in its field `anchors`; a language plugin resolves their symbols ([plugins](plugins.md)).
26. The ticket and the variant a draft names record where a document was created. Where it was used follows from the links, fields, and mentions that name it; it is computed, never stored.

## Storage in the repository

27. A document of a kind with `storage: repository` is a file of a repository whose path matches the kind's `path`. hone holds its ID, number, status, statement links, sources, and navigation links; the file holds its fields and its body. A `document.updated` of such a document MUST NOT set or clear fields (`document-in-repository`).
28. The file is written in the strict YAML profile ([data](data.md)):
    - a file whose name ends in `.md` is the line `---`, the front matter, the line `---`, and the body: everything after that line;
    - any other file is a mapping without a body.

    The front matter or the mapping holds `id`, the document's ID, and the fields of the document, nothing else. A file that breaks this has no data ([data](data.md), rule 10).

29. hone learns the content of a document stored in the repository from a node that reads its file from a working copy. `document.read`, in the document's scope, carries `content`, the document's fields and body as read from its file. It needs `document.edit` on the project. The document MUST be stored in the repository at the event's position (`document-in-hone`). It is not judged by the configuration. The **known content** of a document stored in the repository at a position is the content of its latest accepted `document.read`, or, before any, the content it had when it moved into the repository (rule 31), and none where neither exists. Its known content with the statement links and sources of hone is its content (rule 9), and its content hash is that of rule 12; a document without known content has no content hash.
30. When a kind's `storage` changes, its documents move once. `documents.moved`, in the project's scope, names the kind, `to`, the storage of the kind in the configuration of the project at the event's position, which differs from where its documents are stored (`storage-mismatch`), and `documents`, which maps the ID of every document of the kind that is not deleted and is stored elsewhere, and no other, to its content hash (`documents-mismatch`). It needs `document.edit` on the project.
31. Into the repository, each hash MUST be the content hash of the document at the event's position (`hash-mismatch`). Into hone, each document carries its `content`, its fields and its body as read from its file; the hash MUST be the content hash of that content with the document's statement links and sources (`hash-mismatch`). From the event's position, the documents are stored at `to`; moved into hone, a document's content is the content the event carries. A bound document stays bound: moving does not change its content hash.

## The slot `template`

32. The slot `template` ([plugins](plugins.md)) judges whether a document fulfils its kind: its fields against the kind's `schema` and, where the kind's template is strict, its sections. Its result is none. Its standard plugin is defined in [standard plugins](standard-plugins.md).
33. The plugin of `template` judges `document.submitted` of a document stored in hone and `document.status-set` of every document, with the configuration of the project (rule 5), after the rules of this chapter. A document stored in the repository is judged by its known content (rule 29), and without one as a document without fields and with an empty body. It does not judge updates and edits, so a document may pass through states that a strict template would reject between two of these events.

## State

34. The **state** of a document at a position is computed from the accepted events of its scope and of its project's scope up to that position, and matches `schemas/state/document.schema.json`:
    - `document`, `project`, and `kind`;
    - `stage`: `draft` or `submitted`;
    - `number`, from its number record, absent for a draft;
    - `ticket` and `variant`, where its draft names them;
    - `status`, absent when it has none, and `bound`, present as `true` once it is bound;
    - `storage`: `hone` or `repository`;
    - `content`, present while it is stored in hone, and for a document stored in the repository its known content (rule 29) where it has one: `fields`, the fields that have a value; `links`, each statement link type that has targets, its targets sorted by their bytes; `sources`, present when it has sources, sorted as rule 12 sorts them; and `body`, the text as written;
    - `links`, its navigation links as `{ type, target }` or, for `code`, `{ type, anchor }`, sorted by type and then by target, or by the canonical form of the anchor;
    - `approvals`, as [discussion](discussion.md), rule 23, defines.

    Its content hash, whether it is superseded or binds, and where it is used are computed, never stored.

## Codes

| Code                     | Meaning                                                                                 |
| ------------------------ | --------------------------------------------------------------------------------------- |
| `label-taken`            | Two kinds of a configuration have the same label                                        |
| `kind-unknown`           | A draft names a kind that the configuration of its project does not define              |
| `document-submitted`     | `document.submitted` names a document that is already submitted                         |
| `document-draft`         | An event that needs a submitted document is written for a draft                         |
| `status-missing`         | A submission names no status where the kind has statuses                                |
| `status-unknown`         | A status that the kind does not define, or a status where the kind has none             |
| `status-binding`         | A submission names a binding status                                                     |
| `status-same`            | A status is set that the document has                                                   |
| `document-bound`         | The content of a bound document is changed                                              |
| `document-in-repository` | Content that the repository holds is changed in hone                                    |
| `document-in-hone`       | Content is read from a file for a document stored in hone                               |
| `edit-invalid`           | An edit names a base at or after its position, a passage outside its view, or no change |
| `edit-conflict`          | An edit's passage was changed by an edit unknown to it, or it builds on a rejected edit |
| `storage-mismatch`       | A move names another storage than its kind's, or its documents are already there        |
| `documents-mismatch`     | A move does not name exactly the documents of the kind stored elsewhere                 |
| `hash-mismatch`          | A move names a hash that is not the content hash of its document                        |
