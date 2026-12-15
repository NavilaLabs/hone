# Conformance

An implementation proves its level ([README](README.md#conformance-levels)) with the test cases under `schemas/tests/`. Conformance is proven by the test suite, not by a name. Expected results are written independently of any implementation.

## Test suites

| Suite        | Level  | Checks                                                    |
| ------------ | ------ | --------------------------------------------------------- |
| `profile/`   | Reader | The strict YAML profile ([data](data.md))                 |
| `canonical/` | Reader | The canonical form ([data](data.md))                      |
| `common/`    | Reader | The common definitions of `common.schema.json`            |
| `payloads/`  | Reader | The payloads of the event types ([identity](identity.md)) |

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

`schemas/tests/payloads/<type>.json` exists for every payload schema `schemas/events/<type>.schema.json`. It holds an object with two non-empty lists: every payload of `valid` MUST conform to the schema of the event type, every payload of `invalid` MUST NOT. Signatures are verified by the test cases of the Node level.
