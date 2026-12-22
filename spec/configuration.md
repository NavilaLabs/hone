# Configuration

Level: Reader for the formats; Node for judging configuration events, resolving, and snapshots. Schemas: `schemas/config/layer.schema.json`, `schemas/config/resolved.schema.json`, and `schemas/events/layer.configured`, `ticket.configured`, and `ticket.extended` (`.schema.json`). Test cases: `schemas/tests/payloads/` and `schemas/tests/resolve/` ([conformance](conformance.md)).

This chapter defines the configuration a layer carries, the settings that count at an event's position, packages, the rule "only add and tighten", the resolved configuration, and the snapshot that freezes it per ticket. Layers, projects, and personal layers are defined in [tenancy](tenancy.md), positions and scopes in [history](history.md). The parts of the process configuration (document kinds, ticket fields, steps, profiles, slots, agent documents) get their shape in the chapters that define them.

## A layer's configuration

1. Every layer, project, and personal layer has a **configuration**: an object that matches `schemas/config/layer.schema.json`. Before its first `layer.configured`, it is the empty object.
2. `layer.configured` replaces the whole configuration of the layer whose scope it is written in, `layer/<layer>`; for a project that is `layer/<project>`, for a personal layer `layer/<account>`. It needs `layer.configure` on the layer, except on a personal layer, which only its account configures, without a right ([tenancy](tenancy.md)). It is an event of weight. A layer removes a definition of its own by leaving it out; there is no removal marker. A configuration produced by a generator ([plugins](plugins.md)) is written by this event like any other; nothing records the generator.
3. A configuration has three parts:
   - `packages`, the packages the layer adopts (rules 9 to 13);
   - the **settings** `weight`, `reads`, `signatures`, `capabilities`, and `sessions`;
   - the **process configuration**: every other key.
4. Settings count as they are at an event's position, like rights, and are never frozen with a ticket. For a layer or project X at a position:
   - the event types of weight are those of [identity](identity.md) and every entry of the `weight` lists of the layers of the path of X; for an event in the scope `tenant` or in a personal layer, the path of the top layer;
   - the allowed SSH key types are `signatures.ssh` of the top layer ([identity](identity.md));
   - the project X reads the projects its `reads` names ([tenancy](tenancy.md));
   - the limits of plugins of X are the `capabilities` of the layers of its path ([plugins](plugins.md));
   - storing the full conversation of a session is forbidden in X when a layer of its path sets `sessions.conversation` to `false` ([agents](agents.md)).
5. `reads` MAY be set only in a project's configuration, `signatures` only in the top layer's; a personal layer holds no settings. A configuration that sets a setting elsewhere MUST be rejected with the code `setting-misplaced`.
6. Each entry of `reads` MUST name another project for which a key is claimed at the event's position ([tenancy](tenancy.md), rule 6) (`reads-invalid`); whether that project was created or deleted is not checked, because not every node can read it, and a project that is not there holds nothing to read. Reading is not transitive: a project that a named project reads is not read.

## Directions

7. The schemas of the configuration mark a value with the keyword `tighten` when a lower layer may change it. Its value names the direction that is stricter:

   | `tighten`            | Value                     | A lower value is allowed when                                        |
   | -------------------- | ------------------------- | -------------------------------------------------------------------- |
   | `higher`             | an integer                | it is greater than or equal to the value above                       |
   | `lower`              | an integer                | it is less than or equal to the value above                          |
   | `true`               | a boolean                 | it is `true`, or both are `false`                                    |
   | `false`              | a boolean                 | it is `false`, or both are `true`                                    |
   | `{ "order": [ … ] }` | a string of the list      | it stands at the same place in the list as the value above, or later |
   | `subset`             | an array of unique values | every entry is an entry of the value above                           |
   | `add`                | an object                 | always; its keys merge with those above (rule 15)                    |
   | `add`                | an array of unique values | always; its entries join those above (rule 15)                       |

   The manifest of a plugin names the direction of a parameter in the same words ([plugins](plugins.md)).

   The direction of a value is the `tighten` of the schemas that apply to it through `properties`, `patternProperties`, `additionalProperties` where neither of the two names the key, `prefixItems`, and `items`, each followed through `$ref` and `allOf`. Its **default** is a `default` found in the same way, or in `then` where the value matches `if` and in `else` where it does not. `anyOf`, `oneOf`, `not`, and `dependentSchemas` give neither. This holds for the schemas of the configuration and for the parameter schemas of plugins.

8. A value without `tighten` is **fixed**: a lower layer MAY state it again unchanged, nothing else. An object without `tighten` is not a value of its own: its keys are judged one by one.

## Packages

9. `packages` maps a package name ([data](data.md)) to its **adoption**: the exact version, the hash of the package, and OPTIONALLY `omit`, a list of JSON Pointers into the package's configuration. The format of a package and its hash are defined in [plugins](plugins.md).
10. Events name a package by its hash and never carry its files. A node fetches the files by the hash from the store below ([history](history.md)) and MUST check them against the hash. The store gives no position to an event that names a package whose files it does not hold ([history](history.md), rule 25), so a writer stores the files first. A node that cannot obtain a package MUST NOT judge the event that names it or any later event, and MUST show that it waits.
11. A package whose files are not a valid package makes the adopting event invalid (`package-invalid`). The configuration a package carries has the shape of an addition (`schemas/config/layer.schema.json`, `#/$defs/Addition`): process configuration only.
12. A package suggests roles at most. Adopting it defines no role and grants no right; roles are defined by events of the layer ([tenancy](tenancy.md)). When a tenant is created, the events after `tenant.created` adopt `hone/core` in the top layer's configuration and define the roles `member` and `account`; the product writes them.
13. The **effective configuration** of a layer is built from its packages and its own process configuration:
    1. For each adopted package, its configuration with the value at every pointer of `omit` removed. A pointer of `omit` that names no value MUST be rejected (`omit-without-target`).
    2. The configurations of the packages are joined in the order of the packages' names by their UTF-8 bytes: objects marked `add` and objects without `tighten` key by key, and arrays marked `add` as rule 15.3 joins them. Two packages of one layer MUST NOT set the same key of an object marked `add`, nor any other value that is not joined, even with equal content (`package-conflict`); a layer settles such a conflict with `omit`.
    3. The layer's own process configuration is merged over the packages without any direction: objects key by key, every other value replaced.
    4. Every plugin the result names takes its resolved form, with the hash of its package ([plugins](plugins.md)); a name that resolves to no plugin is rejected there.

    A layer may thereby change anything a package sets. The **source** of a value of the effective configuration is the package whose configuration set it at its pointer, for an object or array that several packages set the first of them in their order, or the layer itself where no package set it or where the layer's own configuration replaced it; the source is part of the value's origin (rule 17).

## Resolving

14. The **resolved configuration** of a ticket at a position is computed from the effective configurations of the layers of its project's path, from the top layer down to the project, then of the personal layer of the account that created the ticket, as the layers are at that position. Starting from the empty object, each effective configuration is merged as the **lower** value into the result so far, the **upper** value (rule 15). Then, where the slot `done` is filled, the `done` of every step is merged as the lower value into the `params` of that slot as the upper value, under that plugin's parameter schema ([plugins](plugins.md), rule 13), and replaced by the result; a conflict there is reported at the pointer of the step's `done`, with the layer of the origin that the step's `done` had before (rule 17), like any other. Where the slot is not filled, the `done` of every step stays as merged. Then every absent value for which `schemas/config/resolved.schema.json` gives a default is written out, in nested objects too, a default written out included. The result MUST match that schema.

    The rules of consistency of a resolution are that it matches `schemas/config/resolved.schema.json` (`resolved-invalid`, naming the pointer of the first mismatch), and [workflow](workflow.md), rules 7 and 8, [documents](documents.md), rule 3, and [plugins](plugins.md), rule 37. They judge where [workflow](workflow.md), rule 9, says.

    Where resolving with the personal layer fails, or the result breaks a rule of consistency, while resolving the same layers without it does not, the ticket's resolution is the one without the personal layer, and a conflict at the pointer `""` with the personal layer is reported (rule 15). A personal layer applies in every project, and one that does not fit a project thereby never keeps its account from starting tickets there.

15. Merging a lower value into an upper value at a pointer, under the schema of that pointer:
    1. The upper value is absent. If the enclosing object is marked `add`, or is the root, the lower value is taken. Otherwise, if the lower value is an object without `tighten`, it is merged into an empty object by rule 15.2. Otherwise, if the schema marks a direction, the lower value is taken when it is allowed against the schema's default (rule 7), or when the schema gives no default. Otherwise the lower value is a conflict.
    2. Both are objects marked `add`, or objects without `tighten`: each key of the lower object is merged into the upper object by this rule; keys only above stay.
    3. Both are arrays marked `add`: the result is the upper array followed by the entries of the lower array that it does not contain, in their order.
    4. The schema marks another direction: the lower value is taken when it is allowed (rule 7); otherwise it is a conflict.
    5. Otherwise the value is fixed: equal values stay; a different lower value is a conflict.

    A **conflict** keeps the upper value and is reported with its pointer and the lower layer. Conflicts are not part of the resolved configuration.

16. **Judging a configuration.** A `layer.configured` of a layer or project X MUST be rejected with the code `loosens`, naming the pointer, when merging X's new effective configuration into the resolution of the layers above X, at the event's position, reports a conflict. The configuration of a personal layer is not judged against any layer, and the plugins it names are resolved only with the layers of a ticket's path; its conflicts and the plugins it names that resolve to none appear when a ticket is resolved. When a layer above later sets a value that a lower layer had set looser or differently, the resolution keeps the upper value and reports the conflict; the event of the layer above is never rejected because of a layer below.

    The rules of the core judge a `layer.configured` in this order, the first failure deciding the code: the settings (`setting-misplaced`, `reads-invalid`); every JSON Schema of the layer's own configuration, which MUST follow the profile of [data](data.md) (`schema-invalid`); each adopted package in the order of the packages' names by their UTF-8 bytes (`package-invalid`, `package-unapproved`, `capability-forbidden`, `dependency-missing`, `omit-without-target`; [plugins](plugins.md)); the effective configuration (`package-conflict`, then for each plugin it names in the order of the pointers by their UTF-8 bytes `plugin-unknown`, `plugin-kind`, `params-invalid`); merging (`loosens`); consistency (`resolved-invalid`, `definition-missing`, `order-cycle`, `label-taken`, `extension-taken`); and for the top layer `last-manager` ([tenancy](tenancy.md), rule 4).

17. **Origins.** Resolving also yields the **origins**: a map from a JSON Pointer into the resolved configuration to the origin of the value there (`schemas/config/resolved.schema.json`, `#/$defs/Origins`). The origin of a value is the entry of the longest pointer that is a prefix of its pointer, itself included. Entries are made as follows:
    - a lower value taken where the upper value was absent, and every entry an `add` array gains, gets an entry at its pointer: the lower layer, and the package if the value's source is one (rule 13);
    - a lower value taken under a direction that differs from the upper value gets an entry at its pointer: the lower layer and its package, and `above`, the entries of `above` of the upper value's origin if that origin sits at the same pointer, followed by the upper value's layer, package, and value;
    - a lower value equal to the upper value changes no origin;
    - inside a value taken by the first two cases, every value whose source differs from that of the nearest enclosing value gets an entry at its pointer: the lower layer, and the package if its source is one;
    - the `done` of a step that the merge of rule 14 replaces gets an entry at its pointer with the origin of the `params` of the slot `done`, and every entry at a pointer below those `params` is repeated at the same place below the step's `done`; the merge then makes its entries below the step's `done` by this rule, with the layer and package of the origin that the step's `done` had before as the lower layer. A step whose `done` is absent counts as having an empty one.

    A default written out has no origin of its own.

18. The resolved configuration is canonical data; its hash is the hash of the data ([data](data.md)). The hash is never stored, because it follows from the data.

## Snapshots

19. `ticket.configured` writes a **snapshot** of a ticket, in the ticket's scope: its resolved configuration and the origins. Both MUST equal the resolution of rule 14 at the event's position, compared as data; otherwise the event MUST be rejected with the code `snapshot-mismatch`.
20. The first `ticket.configured` of a ticket MAY be written by the account that created the ticket; every other one needs `ticket.update-configuration` on the project. A later one switches the ticket to the configuration at its position.
21. The **snapshot** of a ticket is the configuration of its latest accepted `ticket.configured`. A ticket without one has no configuration: an event that the ticket's configuration judges MUST then be rejected with the code `configuration-missing`. Every chapter names the events its rules judge by the configuration; all other events of the ticket, such as text and comments, are judged without it.
22. `ticket.extended` adds to or tightens one ticket's configuration, in the ticket's scope. It needs `ticket.extend` on the project and a ticket with a snapshot (`configuration-missing`). Every JSON Schema of its addition MUST follow the profile of [data](data.md) (`schema-invalid`), and merging its addition as the lower value into the ticket's configuration at the event's position MUST report no conflict (`loosens`).
23. The **configuration of a ticket** at a position is its snapshot, with every accepted `ticket.extended` of the ticket merged into it as a lower value in the order of their positions, those before the latest snapshot included, and then the exceptions in force ([tenancy](tenancy.md)). Values an addition sets have the ticket's project as their origin. An addition that conflicts with a later snapshot keeps the snapshot's value; the conflict is reported.
24. Rules judge a ticket's events only by the configuration of the ticket and the settings at the event's position. Neither reads a layer's process configuration. A document has no snapshot; its events are judged by the configuration of its project ([documents](documents.md)).

## Codes

| Code                    | Meaning                                                                 |
| ----------------------- | ----------------------------------------------------------------------- |
| `setting-misplaced`     | A setting in a configuration that may not hold it                       |
| `reads-invalid`         | `reads` names the project itself or no project with a claimed key       |
| `package-invalid`       | The files of an adopted package are not a valid package                 |
| `omit-without-target`   | A pointer of `omit` names no value of the package's configuration       |
| `package-conflict`      | Two packages of one layer set the same entry or value                   |
| `loosens`               | A configuration or an addition changes a fixed value or loosens a value |
| `resolved-invalid`      | A resolution does not match the schema of the resolved configuration    |
| `schema-invalid`        | A JSON Schema of a configuration breaks the profile of [data](data.md)  |
| `snapshot-mismatch`     | A snapshot differs from the resolution at its position                  |
| `configuration-missing` | An event needs the configuration of a ticket that has no snapshot       |
