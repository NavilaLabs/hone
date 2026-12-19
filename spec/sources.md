# Sources

Level: Reader for the formats and the state; Node for judging sources and pages. Schemas: `Source` and `Sources` of `schemas/common.schema.json`, `schemas/events/page.created.schema.json` and `page.copied.schema.json`, and `schemas/state/page.schema.json`. Test cases: `schemas/tests/common/`, `schemas/tests/payloads/`, `schemas/tests/state/`, and `schemas/tests/hash/` ([conformance](conformance.md)).

This chapter defines sources, how an event that lists them is judged, pages, the copies of web pages, and web research. Documents and their content hash are defined in [documents](documents.md), comment threads and answers in [discussion](discussion.md), observed context in [tickets](tickets.md), the check that requires sources in [standard plugins](standard-plugins.md).

## Sources

1. A **source** is a reference with a fixed state, so whoever reads it later sees what was relied on, not what is there now. It is one of these objects:
   - `{ "document": …, "hash": …, "quote"?: … }`: a document at its content hash ([documents](documents.md), rule 12);
   - `{ "ticket": … }`: a ticket, as it was at the position before the event that names it;
   - `{ "comment": … }`: the ID of the event that wrote a text of a comment thread ([discussion](discussion.md), rules 7 and 8);
   - `{ "answer": … }`: the ID of a `question.answered` ([discussion](discussion.md), rule 20);
   - `{ "page": …, "quote"?: … }`: a page (rule 8);
   - `{ "session": … }`: a session, with the parts accepted before the event that names it ([agents](agents.md));
   - `{ "code": …, "repository"?: …, "hash": …, "quote"?: … }`: code in a file at the SHA-256 of its bytes ([changes](changes.md), rule 17).

2. `quote` marks the passage that was relied on. A document and a page can be cited many times, each time with another passage.
3. The fixed state of a ticket and of a session follows from the position of the event that names it; it is computed, never stored.
4. Documents ([documents](documents.md), rule 9), answers ([discussion](discussion.md), rule 20), changes, and reasons ([changes](changes.md), rules 3 and 9) list their sources as a list in which each source appears once; observed context names one ([tickets](tickets.md), rule 27). Sessions list theirs in their parts ([agents](agents.md)). Listing a source needs no right beyond the right of the event that lists it.

## Judging a source

5. A rule judging an event that lists sources judges each source at the event's position, by what it reads ([history](history.md), rule 16). A source **is found** when the rule reads the accepted creation of the object it names, `ticket.drafted`, `ticket.arrived`, `document.drafted`, `page.created`, or `session.created`, or, for `comment` and `answer`, the accepted event it names, and the scope of that object or event is not deleted. A source that is not found is shown, never checked: an ID does not tell in which project its object lies, so a node cannot tell an object of a project it may not read from one that does not exist.
6. A source that is found MUST name what its form says (`source-invalid`): `document` a document, `ticket` a ticket, `comment` an event of a comment thread that carries a `text`, `answer` a `question.answered`, `page` a page whose `page.copied` was accepted, and `session` a session. Then:
   - `hash` MUST be a content hash the document had at a position before the event ([documents](documents.md), rules 12 and 29) (`hash-unknown`);
   - `quote`, normalized as [documents](documents.md), rule 12, normalizes a body, MUST be contained in the body of the document's content with that hash, or in the page's text, normalized the same way (`quote-missing`).
7. The sources of an event are judged in the order of their list, and for one source in the order of rule 6. The first failure rejects the event with its code.

## Pages

8. A **page** is a copy of a web page, an object of its project. `page.created`, in the project's scope, names the page's ID and creates its scope `project/<project>/page/<page>` ([history](history.md)). `page.copied`, in the page's scope, holds its content:
   - `url`, an absolute URL with the scheme `http` or `https`;
   - `fetched`, the time at which the citing machine says it fetched the page, which is shown, never checked;
   - `text`, the page as plain text. How a machine turns a page into plain text is the product's business.

   Both events need `page.copy` on the project. A machine writes them one after another.

9. A page is copied once: a `page.copied` in the scope of a page whose `page.copied` was accepted MUST be rejected (`page-copied`). A page never changes; a later state of the web page is a new page. A page has no draft, no number, and no configuration that judges it.
10. A page is made by the machine that cites it, so hone keeps exactly what that agent or person saw. A node and a server MUST NOT fetch a URL to judge an event or to compute a state.
11. A page is deleted with `scope.deleted` ([history](history.md), rule 19), for example when it holds personal data. From then on, a source that names it is not found (rule 5).

## Web research

12. Web research is a document of its project with its sources, of the kind `research` that `hone/standard` presets ([documents](documents.md), rule 4). That an agent summarized it follows from the agents its events name ([identity](identity.md), rule 22); it is computed, never stored. A layer requires sources with the check `hone/core/sourced` ([standard plugins](standard-plugins.md)).

## State

13. The **state** of a page at a position is computed from the accepted events of its scope and of its project's scope up to that position, and matches `schemas/state/page.schema.json`: `page` and `project`, and once it is copied `url`, `fetched`, and `text`. Where it is cited is computed, never stored.

## Codes

| Code             | Meaning                                                                               |
| ---------------- | ------------------------------------------------------------------------------------- |
| `source-invalid` | A source names an object or event of another kind, or a page that was never copied    |
| `hash-unknown`   | A source names a content hash its document never had                                  |
| `quote-missing`  | A source quotes a passage that the document at that hash or the page does not contain |
| `page-copied`    | A page is copied a second time                                                        |
