# Plugins

Level: Reader for the formats; Node for packages, approvals, and rules; Full for checks, language plugins, and generators. Schemas: `schemas/plugin.schema.json`, `schemas/events/package.approved` and `check.recorded` (`.schema.json`), and the parts `slots`, `languages`, and `capabilities` of `schemas/config/layer.schema.json` and `resolved.schema.json`. Test cases: `schemas/tests/payloads/`, `schemas/tests/plugin/`, and `schemas/tests/tree/` ([conformance](conformance.md)).

This chapter defines plugins and their kinds, packages and their manifest, approvals and capabilities, the contract of rules with the query, checks and their recorded results, language plugins, and generators. The configuration that names plugins is defined in [configuration](configuration.md), the slots of the workflow and their results in [workflow](workflow.md), the plugins of `hone/core` in [standard plugins](standard-plugins.md).

## Plugins

1. A **plugin** is a WebAssembly module for WASI preview 1 in a package (rule 6). Its **kind** follows from the entry points it exports:

   | Kind      | Entry points            | Runs                                                         |
   | --------- | ----------------------- | ------------------------------------------------------------ |
   | rule      | `rule`                  | On every node, when it judges an event (rules 20 to 28)      |
   | check     | `check`                 | On one node, over a working copy (rules 29 to 36)            |
   | language  | `resolve`, `public_api` | For checks, over the files of its languages (rules 37 to 41) |
   | generator | `generate`              | On one node, to draft events of a layer (rule 42)            |

   A module MUST export the entry points of exactly one kind. Entry points named `x-<name>` are free; the protocol never calls them.

2. The **binding** between host and module is the plug-in ABI of Extism, version 1 ([kernel](https://github.com/extism/extism/tree/main/kernel)): an entry point is an export without parameters that returns an `i32`, `0` for success; it reads its input and writes its output through the functions of the module `extism:host/env`; it calls the host functions of this chapter (`query`, `resolve`, `public_api`) as imports of the module `extism:host/user`. A host that is not Extism MUST provide the functions of `extism:host/env` with the same behaviour.
3. Input and output are UTF-8 JSON. The input of an entry point and the output of a host function match their definitions in `schemas/plugin.schema.json`; an output of a plugin that is not JSON or does not match its definition is a **failure** of the call, like a trap, a return value other than `0`, or an error the module sets through the binding.
4. The host calls every entry point on a fresh instance of the module. A module gets no arguments and no standard input; its standard output and standard error are discarded.
5. A module MUST use only the features of WebAssembly 2.0 without threads and without relaxed SIMD. The host MUST canonicalize the NaN results of floating-point instructions, so that every node computes the same bits.

## Packages

6. A **package** is a tree of files:
   - `manifest.yaml`, the **manifest**: data in the strict YAML profile ([data](data.md)) that matches `#/$defs/Manifest` of `schemas/plugin.schema.json`;
   - OPTIONALLY `config.yaml`, the package's configuration in the same profile, an addition ([configuration](configuration.md));
   - `plugins/<name>.wasm` for every plugin the manifest names, and no other file under `plugins/`.

   Every path MUST be a repository path ([tickets](tickets.md)) and every file a regular file; a package holds no symbolic link. How a package travels, as an archive or a link, is not part of the protocol.

7. The **tree hash** of a tree of files is `sha256:` followed by the SHA-256, in lowercase hexadecimal, of a text with one line per file, sorted by the UTF-8 bytes of the path: the lowercase hexadecimal SHA-256 of the file's content, two spaces, the path relative to the tree's root with `/` between its parts, and a line feed. A symbolic link counts as a file whose content is the UTF-8 bytes of its target. Directories, modes, and times do not count. This is the format of `sha256sum`, so `find . -type f | LC_ALL=C sort | …` reproduces it.
8. The hash of a package is its tree hash. An adoption names it ([configuration](configuration.md)); the package's manifest MUST then name the adopted package and version (`package-invalid`).
9. A package is **valid** when its files follow rule 6, every module loads and follows rules 1 and 5, and its manifest follows these rules; otherwise it is invalid (`package-invalid`):
   - `protocol` is not greater than the protocol version of the tenant at the position of the event that names the package ([identity](identity.md));
   - a rule requests `fuel` and `memory` and no other capability; a check, a language plugin, or a generator requests no `fuel`; only a check requests `commands`;
   - a language plugin names `extensions`, no other plugin does;
   - `params` is a JSON Schema (2020-12) that follows the profile of [data](data.md), rule 22, and whose instances are objects; its keyword `tighten` takes the values of [configuration](configuration.md), rule 7, at the properties it marks.

   An implementation SHOULD show which imports of a module go beyond its requested capabilities.

10. Each entry of `dependencies` names a package that MUST be adopted, by the layer that adopts the depending package or a layer above it, at the position of the adoption, in a **compatible** version: the same major version and at least the version named; for a major version `0`, the same minor version as well (`dependency-missing`).

## Naming a plugin

11. A layer names a plugin as `<package>/<plugin>`: the name of an adopted package and the name of a plugin of its manifest. The name means the package as it is adopted by the layer whose configuration sets the value, or, if that layer does not adopt it, by the nearest layer above it; a value from a package's configuration names packages as the adopting layer does. A name that no such adoption or no plugin of its manifest matches is rejected (`plugin-unknown`). A lower layer that adopts another version of the package thereby changes nothing a layer above set.
12. A plugin of the wrong kind for its place is rejected (`plugin-kind`): a slot takes a rule, a check of a step a rule or a check, an entry of `languages` a language plugin.
13. Before the merge of [configuration](configuration.md), rule 15, every plugin a layer names takes its **resolved form**: `{ plugin, package, params }`, with the package's hash and the `params` the layer states, the empty object where it states none. These `params` with every absent property for which the plugin's parameter schema gives a `default` written out, in nested objects too, MUST match the parameter schema (`params-invalid`). Merging compares the resolved form; at `params`, the plugin's parameter schema stands in for the schema of the configuration, so a lower layer changes a parameter only in the direction its `tighten` names. Where the merge takes a resolved form because the upper value is absent, its `params` get every default written out first; a lower layer that names the same plugin states only the parameters it changes.

## Approvals

14. `package.approved`, in a layer's scope, approves a package with its plugins and their capabilities for that layer and every layer and project below it. It names the package's hash. It needs `plugin.approve` on the layer and is an event of weight ([identity](identity.md)). The package MUST be valid (`package-invalid`), and its requests MUST stay within the limits of the layer at the event's position (rule 18, `capability-forbidden`).
15. A package with plugins is **approved** for a layer at a position when an accepted `package.approved` of its hash stands in the scope of that layer or a layer above it, at an earlier position. A layer MUST adopt only packages with plugins that are approved for it (`package-unapproved`). A package without plugins needs no approval. A personal layer hangs below no layer, so it adopts only packages without plugins. An approval is never withdrawn; a layer stops using a package by no longer adopting it.
16. When a tenant is created, the events that adopt `hone/core` ([configuration](configuration.md)) are preceded by its approval in the top layer.

## Capabilities

17. A plugin requests **capabilities** in its manifest, each with a reason: `memory`, the most memory of one call, in bytes; `fuel` (rule 23); `time`, the most time of one call, in milliseconds; `hosts` it reaches; `paths` outside the working copy it reads, each with everything below it; `env`, environment variables it reads; `commands` (rule 32). A plugin gets nothing it did not request.
18. `capabilities` in a layer's configuration is a setting ([configuration](configuration.md)): limits for the plugins of the layer's subtree. The **limits** of a layer at a position are the `capabilities` of the layers of its path, the top first, merged by their directions; an absent value sets no limit. A request **stays within** the limits when every host it requests is an entry of `hosts`, every path is an entry of `paths` or below one, the program of every command is an entry of `commands`, every variable is an entry of `env`, and `memory`, `fuel`, and `time` are not greater than the limits.
19. The limits judge `package.approved` (rule 14), every `layer.configured` that adopts a package, against the limits of the layer at its position (`capability-forbidden`), and `check.recorded` (rule 34). They do not judge rules already named by a snapshot ([configuration](configuration.md)).

## Rules

20. A **rule** judges an event at its position ([history](history.md)). The chapters name the slots and the events each judges ([workflow](workflow.md), rule 32; [tickets](tickets.md), rule 16; [documents](documents.md), rule 33; [changes](changes.md), rule 13). The host calls `rule` with `#/$defs/RuleInput`: the protocol version, the slot, the positioned event, the configuration the event is judged by, and the plugin's parameters; for a check of a step also its `label`, and where the slot judges the recorded result of a check of a step, that `check` (rule 36). A slot that no plugin fills in the configuration the event is judged by accepts every event it judges; where its slot has a result, its chapter names the result without a plugin.
21. A rule gets no network, no files, and no environment variables. Every function of WASI other than the clock and random numbers fails with the error `notcapable`.
22. The clock of a rule, real time and monotonic alike, is the time of the judged event's position, in nanoseconds. Its random bytes are the SHA-256 of a **seed** followed by a counter, for the counters 0, 1, 2, … as 8 bytes big-endian, joined in order across the whole call; the seed is the SHA-256 of the 16 bytes of the judged event's ID.
23. A rule is limited by **fuel**: one unit for every instruction its module executes, except `nop`, `drop`, `block`, `loop`, `unreachable`, `return`, `else`, and `end`, which cost nothing; `memory.copy`, `memory.fill`, and `memory.init` cost one unit more per byte, `memory.grow` one more per page, and `table.copy`, `table.fill`, `table.init`, and `table.grow` one more per element. Host functions and the binding's functions cost nothing. A call whose consumption exceeds the `fuel` of the manifest is a failure, also when the host detects it only after the call returned. Its memory is limited to the `memory` of the manifest: a `memory.grow` beyond it returns `-1`.
24. The host function `query` takes `#/$defs/QueryInput` and returns `#/$defs/QueryOutput`: the accepted events at positions before the judged event, in the order of their positions, each positioned with the result of its verdict where it has one. An event is returned when its scope is a scope of `scopes`, or begins with such a scope and `/` where `below` is set, and when its type is one of `types`, if given. Rejected events are never returned. A scope that the rule may not read ([history](history.md), rule 16) returns the error `scope-unreadable` instead, for the first such scope in the order of `scopes`.
25. The output of `rule` is `#/$defs/RuleOutput`, a **verdict**: accepted, with the slot's **result** where the chapter of the slot defines one; or rejected, with at least one finding. A result in a slot without results, or a result that does not match the slot's definition, is a failure.
26. A **finding** is a code, a message, and OPTIONALLY the ID of the object concerned (`schemas/common.schema.json`, `#/$defs/Finding`). Findings have no levels. A rejected verdict rejects the event; its code is the code of the first finding, and the verdict carries every finding.
27. A failure of a rule's call rejects the judged event with the code `plugin-failed`, on every node alike.
28. Where several rules judge one event, the chapter of the event names their order; the first that rejects decides, and the later ones are not called.

## Checks

29. A **check** looks at a working copy on one node. A **working copy** is a tree of files of a repository; which files belong to it is not part of the protocol. Every path of a working copy MUST be a repository path ([tickets](tickets.md)). Its **working-copy hash** is its tree hash (rule 7).
30. The host calls `check` with `#/$defs/CheckInput`. The working copy is readable, never writable, at `/work`. Where the caller gives a second working copy, the **base**, such as the state a step started from, it is readable, never writable, at `/base`, and the input names `base`; which base to give is the caller's choice; every requested path is readable at that same path. The module reads the environment variables it requested, where they are set, and reaches the hosts it requested through the binding's HTTP function. Its clock and random numbers are real. A call that runs longer than the `time` of the manifest is a failure.
31. The output of `check` is `#/$defs/CheckOutput`: findings, and OPTIONALLY **facts**, a map from a name to a value of the data model ([data](data.md)), such as `committed` or `branch`. A check **passes** when it has no finding.
32. **Commands.** Before the call, the host runs every command of the manifest, in the order of the map: its program with its arguments, without a shell, in the root of the working copy, with an empty standard input and only the requested environment variables. It passes each command's exit code, its standard output and standard error, each the first 1 MiB with bytes that are not UTF-8 replaced, and whether one was cut, as `commands`; `exit` is absent when the program did not end by itself. The time of the commands counts toward the call's `time`. A plugin never starts a program.
33. A failure of a check records nothing.
34. `check.recorded`, in a project's scope, records a check's result: the plugin in its resolved form, the working-copy hash, the base's working-copy hash where the check had a base, the findings, and OPTIONALLY the facts. It needs `check.record` on the project. The plugin MUST be a check (`plugin-kind`) of a package approved for the project (`package-unapproved`) whose requests stay within the project's limits at the event's position (`capability-forbidden`), and the parameters MUST match its parameter schema (`params-invalid`). The node that ran the check is the event's device ([identity](identity.md)).
35. No node runs a check again to judge an event. A recorded result serves every ticket of the project that reads its scope.

## Checks of a step

36. Each entry of a step's `checks.before-start` and `checks.before-complete` ([workflow](workflow.md)) names a rule or a check:
    - a rule judges the event itself, with the slot of the entry and its label;
    - for a check, the plugin of the slot `before-start` or `before-complete` judges the event, with the entry as `check` and its label.

    The standard plugin of both slots, `hone/core/recorded`, accepts the event for a check when it names a working-copy hash (`working-copy-missing`) and an accepted `check.recorded` in the scope of the ticket's project, before the event, names the same plugin, package, and parameters, compared as data, and that hash, and passes (`check-missing`). Their parameters, such as whose results count, are defined in [standard plugins](standard-plugins.md).

## Language plugins

37. `languages` in a layer's configuration maps the name of a language to a language plugin; lower layers add entries. Among the language plugins of a configuration, two MUST NOT name a common extension (`extension-taken`); this is judged where [workflow](workflow.md), rule 9, judges consistency.
38. A file belongs to the language plugin one of whose extensions equals the end of the file's name after a `.`, compared in lowercase; where several match, the longest extension decides.
39. A check reaches the language plugins of its project, the `languages` of the resolution of the layers of the project's path ([configuration](configuration.md)) as the node holds them, through the host functions `resolve` and `public_api`, which take the input of the entry point of the same name. The host calls each language plugin once per call of the host function, with the symbols or files that belong to it, and joins the results in the order of the input. A failure of a language plugin is a failure of the check.
40. `resolve` takes `{ protocol, symbols }`, a non-empty list of `{ path, symbol }`, where `symbol` is the part of an anchor after the path ([tickets](tickets.md)), and returns one result per symbol, in order: `found` with an OPTIONAL line counted from 1, `missing`, or `unparsable` with a message. `public_api` takes `{ protocol, paths }`, with `base: true` for the files of the base, and returns one result per file, in order: `ok` with `symbols`, one entry per public declaration, or `unparsable` with a message. For a file that belongs to no language plugin, the host gives the result `unsupported` without calling one. A result list of another length is a failure.
41. An entry of `public_api` has the fields of `#/$defs/PublicApiEntry`. `symbol`, `kind`, and `text` are REQUIRED, the rest is absent where a declaration has no such part; a list is never empty and a flag is present only as `true`, so each declaration has one form. A _type_ is source text in token form: one space between two words and after a comma, no other space, and no comma before a closing bracket. Two results describe the same public API when the sets of their entries, each projected and in canonical form ([data](data.md)), are equal. The projection drops `line`, `text`, and `extra`, the `default` of every parameter, and the `name` of every parameter whose `passing` is `positional`, and sorts `modifiers` and `attributes`. A plugin MUST give the same entries for the same API.

## Generators

42. A **generator** drafts events of a layer from an outside source, on one node, never while an event is judged. The host calls `generate` with `#/$defs/GenerateInput`: its parameters and the current configuration of the layer. It gets the capabilities it requested, a real clock, and real random numbers. Its output, `#/$defs/GenerateOutput`, is a list of drafts, each a type, a scope, and a payload. An account that holds the rights signs them as ordinary events; nothing records that a generator drafted them.

## Codes

| Code                   | Meaning                                                                             |
| ---------------------- | ----------------------------------------------------------------------------------- |
| `package-invalid`      | A package's files, modules, or manifest break the rules of a package                |
| `dependency-missing`   | A dependency of an adopted package is not adopted in a compatible version           |
| `plugin-unknown`       | A plugin name that no adopted package or no plugin of its manifest matches          |
| `plugin-kind`          | A plugin of the wrong kind for its place                                            |
| `params-invalid`       | Parameters that do not match the plugin's parameter schema                          |
| `package-unapproved`   | A package with plugins is used without an approval for the layer                    |
| `capability-forbidden` | A plugin requests more than the limits of the layer allow                           |
| `plugin-failed`        | A rule failed: trap, fuel, invalid output, or an error                              |
| `extension-taken`      | Two language plugins of a configuration name a common extension                     |
| `working-copy-missing` | An event that a check of its step judges names no working-copy hash                 |
| `check-missing`        | No passing recorded result of a check of the step for the event's working-copy hash |
