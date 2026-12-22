# Conformance

An implementation proves its level ([README](README.md#conformance-levels)) with the test cases under `schemas/tests/`. Conformance is proven by the test suite, not by a name. Expected results are written independently of any implementation.

## Test suites

| Suite        | Level  | Checks                                         |
| ------------ | ------ | ---------------------------------------------- |
| `profile/`   | Reader | The strict YAML profile ([data](data.md))      |
| `canonical/` | Reader | The canonical form ([data](data.md))           |
| `common/`    | Reader | The common definitions of `common.schema.json` |
| `payloads/`  | Reader | The payloads of the event types                |
| `events/`    | Reader | The envelope of an event                       |
| `state/`     | Reader | The state of objects computed from events      |
| `hash/`      | Reader | The content hash of documents                  |
| `plugin/`    | Reader | The manifest and the JSON of plugins           |
| `tree/`      | Node   | The tree hash of packages and working copies   |
| `schema/`    | Node   | The profile of JSON Schemas ([data](data.md))  |
| `resolve/`   | Node   | The resolved configuration and its origins     |
| `judge/`     | Node   | The verdicts on events with real signatures    |
| `rules/`     | Node   | The verdicts of the standard plugins           |
| `checks/`    | Full   | The results of the standard checks             |

An implementation of a level MUST pass every suite of that level and of the levels below it.

## YAML profile

`schemas/tests/profile/` holds single YAML files.

- `valid/<case>.yaml` MUST be accepted and MUST yield the data of `valid/<case>.json`, compared as data.
- `invalid/<case>.yaml` MUST be rejected as a whole. `invalid/expected.txt` has one line per file, sorted: the file name, a space, and the code `yaml-profile`.

## Canonical form

`schemas/tests/canonical/<case>.json` is data in any JSON notation. Its canonical form MUST equal the bytes of `<case>.canonical` exactly, which end without a line break.

## Common definitions

`schemas/tests/common/values.json` maps the name of every definition in `common.schema.json` to an object with two lists: every value of `valid` MUST conform to the definition, every value of `invalid` MUST NOT. Format assertions (`date`, `date-time`) are part of the definition.

## Payloads

`schemas/tests/payloads/<type>.json` exists for every payload schema `schemas/events/<type>.schema.json`. It holds an object with two non-empty lists: every payload of `valid` MUST conform to the schema of the event type, every payload of `invalid` MUST NOT. Signatures are verified by the test cases of `judge/`.

## Events

`schemas/tests/events/valid/<case>.json` is an event that MUST pass the checks of [history](history.md), rule 3. `schemas/tests/events/invalid/<case>.json` MUST fail them; `invalid/expected.txt` has one line per file, sorted: the file name, a space, and the code of the first failing check. Signatures in these cases are well-formed but not real; they are verified by the test cases of `judge/`.

## State

`schemas/tests/state/<case>.json` holds an object with a `description`, a list `events`, and the expected states. Each entry of `events` is a positioned event ([history](history.md), rule 7) with its `verdict`, `accepted` or `rejected`, for a rejected one its `code`, and for an accepted one the `result` where its chapter defines one ([history](history.md), rule 11); positions count from 1 without gaps. A reader takes the verdicts and results as given. `tickets` maps the ID of every ticket the events name to its state after the last event, which MUST equal the state the implementation computes ([tickets](tickets.md)), compared as data, and matches `schemas/state/ticket.schema.json`; `accounts` and `layers` do the same for every account and every layer, project, and personal layer the events name ([identity](identity.md), [tenancy](tenancy.md)), with `schemas/state/account.schema.json` and `layer.schema.json`; `documents`, `threads`, `questions`, `pages`, `sessions`, and `changes` do the same for every document, thread, question, page, session, and change the events name ([documents](documents.md), [discussion](discussion.md), [sources](sources.md), [agents](agents.md), [changes](changes.md)), with `schemas/state/document.schema.json`, `thread.schema.json`, `question.schema.json`, `page.schema.json`, `session.schema.json`, and `change.schema.json`. A case leaves out the member of a kind of object it does not name.

## Content hash

`schemas/tests/hash/<case>.json` holds an object with a `description`, a document's `content` (`fields`, statement `links`, `sources` where it has any, and the `body` as written), and its `hash`, which an implementation MUST compute ([documents](documents.md), rule 12).

## Plugin formats

`schemas/tests/plugin/values.json` maps the name of every definition in `schemas/plugin.schema.json` to an object with two non-empty lists: every value of `valid` MUST conform to the definition, every value of `invalid` MUST NOT.

## Profile of JSON Schemas

`schemas/tests/schema/<case>.json` holds an object with a `description`, a `schema`, and either `outside`, `true` for a schema that breaks the profile ([data](data.md), rule 22), which an implementation MUST reject, or `valid` and `invalid`, two lists of values: every value of `valid` MUST conform to the schema, every value of `invalid` MUST NOT.

## Resolving

`schemas/tests/resolve/<case>.json` holds an object with a `description`; OPTIONALLY `packages`, a map from the hash of a package to the package as data: its `manifest` (`schemas/plugin.schema.json`, `#/$defs/Manifest`) and, where it has one, its `configuration` (`config.yaml`, [plugins](plugins.md), rule 6); `layers`, the layers of a project's path from the top layer down to the project, each `{ layer, configuration }` with its configuration as `layer.configured` writes it; OPTIONALLY `personal`, the personal layer of the account that created the ticket, in the same form; and `expected`. A reader takes the packages as given, without their files and without checking their hashes, and takes every plugin as of the kind its place needs. Resolving ([configuration](configuration.md), rules 13 to 17) MUST give one of:

- `resolved` and `origins` of `expected`, compared as data, and the conflicts of `conflicts`, each `{ pointer, layer }` with the lower layer, in that order: by the place of the lower layer in the order of resolving, then by the UTF-8 bytes of the pointer. `expected` names `conflicts` only where there are any.
- a failure with the codes of `codes`, in that order.

## Judging

`schemas/tests/judge/<case>.json` holds an object with a `description`, a list `events`, and the states `accounts` and `layers`, all in the form of the state test cases. Unlike there, every signature is real, and `accounts` and `layers` name every account and every layer and project of the tenant. A node that is given only the positioned events MUST reach the verdict of every event, for a rejected one with its `code`, and the states after the last event. Messages are not compared.

## Rules

`schemas/tests/rules/<plugin>/<case>.json` exists for every rule of `hone/core` ([standard plugins](standard-plugins.md)) and holds an object with a `description`, a list `events`, the history before the judged event in the form of the state test cases, `input`, the input of `rule` (`schemas/plugin.schema.json`, `#/$defs/RuleInput`) whose event follows the last of `events`, and `expected`. The plugin, called with `input` and a query over the accepted events of `events`, MUST return the verdict of `expected`: for `accepted`, the `result` where `expected` names one and none otherwise; for `rejected`, findings whose codes are the list `codes`, in that order. Messages are not compared.

## Tree hash

Every directory of `schemas/tests/tree/` is a tree of files, symbolic links included. `expected.txt` has one line per directory, sorted: its name, a space, and its tree hash ([plugins](plugins.md), rule 7), which an implementation MUST compute.

## Checks

`schemas/tests/checks/<plugin>/<case>.json` exists for every check of `hone/core` ([standard plugins](standard-plugins.md)) and holds an object with a `description`; `input`, the input of `check` (`schemas/plugin.schema.json`, `#/$defs/CheckInput`); `work`, the files of the working copy, and, exactly when `input` names `base`, `base`, the files of the base, each a map from a path to its text; `public_api`, the results of the language plugins, `work` and `base` each a map from a path to the result of `public_api` for that file, where a file without an entry is never asked for; and `expected`. The check, called with `input` over these files, with `public_api` answering from `public_api`, MUST return findings whose codes are the list `codes` of `expected`, in that order, and the facts of `expected`, compared as data, or none where `expected` names none. Messages are not compared.
