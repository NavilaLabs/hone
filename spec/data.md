# Data

Level: Reader; Node for the profile of JSON Schemas. Schema: `schemas/common.schema.json`. Test cases: `schemas/tests/profile/`, `schemas/tests/canonical/`, and `schemas/tests/schema/` ([conformance](conformance.md)).

This chapter defines the building blocks every other format uses: the data model, its canonical form, the strict YAML profile, IDs, numbers, names, times, and the profile of the JSON Schemas that configurations and manifests carry.

## Data model

1. Every format of the protocol is JSON data: objects, events, documents, the configuration of a layer, the resolved configuration, plugin input and output, and the package manifest. Rules, hashes, and schemas operate on the data, never on the bytes of a notation.
2. A value is a string, an integer, `true`, `false`, `null`, an array, or an object with string keys. An integer MUST lie in the range −(2^53−1) to 2^53−1. Floating-point numbers are not part of the data model: a JSON number with a fraction or an exponent is invalid, even where its value is whole (`1.0`, `1e3`).
3. An object MUST NOT have two members with the same key.
4. Strings are Unicode. Text in JSON is UTF-8 without a byte order mark.

## Extensions

5. Where the protocol fixes a set of names (the fields of a format, event types, rights, link types, ticket relation types), a name that starts with `x-` is an **extension**. An implementation MUST accept and preserve extensions, MUST NOT interpret them in a rule of the protocol, and MUST NOT reject data because of them.
6. An implementation MUST preserve fields it does not know when it stores or forwards data, so that data written by a later version survives a round trip through an earlier one.

## Canonical form and hashes

7. The **canonical form** of data is its serialization according to the JSON Canonicalization Scheme (RFC 8785). Because the data model has only integers, every number is written as a decimal integer without a sign for zero, without leading zeros, and without a fraction or an exponent.
8. A **hash** is written `sha256:` followed by the 64 lowercase hexadecimal digits of the SHA-256 of a byte sequence. Unless a chapter says otherwise, the hash of data is the hash of the UTF-8 bytes of its canonical form.

## Strict YAML profile

9. Wherever people write data as text (the fields of a document in the repository, the configuration of a layer, a package manifest), the notation is YAML in the following strict profile. It allows only the subset of YAML that every parser reads as the same data.
   1. YAML 1.2, UTF-8 without a byte order mark, exactly one document per file. The only allowed directive is `%YAML 1.2`.
   2. Values are those of the data model (rule 2): strings, integers in range, `true`, `false`, and `null`, plus sequences and mappings with string keys.
   3. Anchors, aliases, tags, merge keys (`<<`), duplicate keys, keys that are not strings, complex keys, and empty values are not allowed. `null` is written `null`.
   4. A string that a YAML parser could read as something else MUST be quoted. This covers at least `yes`, `no`, `on`, `off`, `y`, `n`, every capitalization of `true`, `false`, and `null`, `~`, and anything that could be read as a number in YAML 1.1 or 1.2, such as `1.5`, `010`, `0x1F`, `0o17`, `1:30`, `9e10`, `.inf`, and `.nan`. Every other string MAY stand without quotes.
   5. A date or a time (rules 18 and 19) is a string, never a date type, whether it is quoted or not.
10. Text that violates the profile has no data: an implementation MUST reject it as a whole with the code `yaml-profile` and MUST NOT use any part of it. An implementation MUST detect anchors, aliases, tags, and duplicate keys even where its YAML parser accepts them silently.
11. Two notations of the same data are equal for every purpose of the protocol: order of keys, quoting, flow or block style, and comments do not matter.

## IDs

12. Every object and every event has an **ID**: a UUIDv7 (RFC 9562) created by the writing device. It is written as 36 characters in lowercase, the hexadecimal groups of 8, 4, 4, 4, and 12 digits separated by hyphens. The version digit MUST be `7` and the variant bits MUST be `10`.
13. An object that an event creates has the ID of that event, so the payload does not name it; only `tenant.created` ([tenancy](tenancy.md)) and `device.requested` ([identity](identity.md)) name IDs of further objects they create. No two events have the same ID ([history](history.md), rule 9), and so no two objects have. An ID never changes and is never given to anything else. References store IDs. An ID has no prefix for the type of the object; which type an ID refers to follows from the field or the event that holds it.
14. The time in a UUIDv7 is the time at which the writing device claims to have created it. No rule of the protocol depends on it ([history](history.md)).

## Numbers

15. Tickets, questions, and documents have a **number** besides their ID: a positive integer, counted from 1 without gaps in the order of submission; a draft has none. Tickets and questions are counted per project; documents per project and document kind. How a number is assigned is defined in [history](history.md).
16. A number is a display key for people, never a reference. Display forms are informative: `#42` and `webshop#42` for tickets, `Q 7` and `webshop Q 7` for questions, `ADR 12` for documents, with the label of the document kind.

## Names

17. A **name** is a string that matches `[a-z][a-z0-9]*(-[a-z0-9]+)*` and is at most 64 characters long. Names identify definitions within their map: document kinds, document statuses, ticket fields, ticket statuses, priorities, steps, profiles, outcomes, check labels, roles, groups, and link types. A **qualified name** is one or more names joined by `.`, such as the event type `ticket.created` or the right `document.approve`. A **package name** is two names joined by `/`, a namespace and a name, such as `hone/core`.

## Times and durations

18. A **date** is a string `YYYY-MM-DD` with a valid calendar day.
19. A **time** is a string `YYYY-MM-DDTHH:MM:SS.sssZ` in UTC with exactly three digits of milliseconds.
20. A **duration** is an integer number of minutes, at least 0.

## Protocol version

21. The protocol version is a positive integer. This specification describes version 1. Formats that state a version do so in a field `protocol`; how the version of a tenant's history is set is defined in [history](history.md).

## Profile of JSON Schemas

22. Every node evaluates the JSON Schemas that data of the protocol carries: the `schema` of a document kind ([documents](documents.md)) and the `params` of a plugin in a manifest ([plugins](plugins.md)). So that every implementation reaches the same result, such a schema MUST be a JSON Schema 2020-12 that follows this **profile**:
    1. It is valid against the meta-schema of JSON Schema 2020-12. `$schema`, where present, is `https://json-schema.org/draft/2020-12/schema`.
    2. It holds none of the keywords `$id`, `$anchor`, `$dynamicRef`, `$dynamicAnchor`, `$recursiveRef`, `$recursiveAnchor`, and `$vocabulary`.
    3. Every `$ref` is `#` or `#` followed by a JSON Pointer (RFC 6901) that names a schema of the same schema: a place that the keywords of JSON Schema 2020-12 that hold schemas, such as `$defs`, `properties`, and `allOf`, reach from the root. A place below a keyword that 2020-12 does not define, such as `definitions`, is no schema.
    4. No chain of `$ref` leads from a schema back to itself unless it passes a keyword that applies a schema to a member or an item of the value: `properties`, `patternProperties`, `additionalProperties`, `unevaluatedProperties`, `propertyNames`, `prefixItems`, `items`, `contains`, or `unevaluatedItems`.
    5. Every `pattern`, and every key of `patternProperties`, is an optional `^`, an I-Regexp (RFC 9485, Section 3), and an optional `$`. As JSON Schema defines it, a string matches when the I-Regexp matches a part of it that starts at the beginning of the string where `^` stands, and ends at its end where `$` stands. Outside a character class, `^` and `$` stand only there: the I-Regexp writes the characters as `\^` and `[$]`. Where `^` or `$` stands, the I-Regexp holds no `|` outside parentheses. Both keep a pattern from meaning one thing here and another in other tools, which read `^` and `$` as anchors anywhere.
23. Evaluating a schema of the profile, the format `date` asserts a date (rule 18) and the format `date-time` a time (rule 19); every other format is an annotation and asserts nothing. A keyword that JSON Schema 2020-12 does not define, such as `tighten` ([configuration](configuration.md)), is an annotation.
24. Each chapter names the code for a schema that breaks the profile: `package-invalid` in a manifest ([plugins](plugins.md)), `schema-invalid` in a configuration ([configuration](configuration.md)).
