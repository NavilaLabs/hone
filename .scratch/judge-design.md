# Step 3 of Section 16: design and order of the work (2026-12-22)

Step 3: judge everything else, build the new command line on it, delete design-1. Status: approved by the user on
2026-12-22, design and division.

## Answers of the user (2026-12-22)

- **J1** Checkpoints: when a history moves to a server, hone creates a bot account with a device
  for the server, certified in the tenant. The server judges everything anyway and signs, on
  request, the verdicts a device cannot reach itself: after a late join, a deletion, a moved
  layer or ticket, and for projects a project `reads` that the device may not read.
- **J2** The store refuses before a position an event that names a package whose files it lacks
  (new duty in `spec/history.md`, rule 25). A device uploads the files first.
- **J3** Content goes only to a device whose account reads an event that names it (replaces S8).
- **J4** `last-manager` counts a key only where its type is allowed at the position; a
  `layer.configured` of the top layer that would lock every manager out is `last-manager`.
- **J5** Where resolving a ticket fails only because of the personal layer, the personal layer is
  left out of that ticket whole and reported as a conflict at the pointer `""` with its layer.
- **J6** JSON Schemas in configurations and manifests follow a strict profile: 2020-12, `$ref`
  only to fragments of the same schema, no `$id`, `$dynamicRef`, `$dynamicAnchor`,
  `$vocabulary`; `format` asserts only `date` and `date-time` (`spec/data.md`, rules 18, 19),
  every other format is an annotation; `pattern` and `patternProperties` use I-Regexp
  (RFC 9485) with the unanchored search of JSON Schema. Violations: `package-invalid` in a
  manifest, the new code `schema-invalid` in a configuration or addition.
- **J7** `hone/core` leaves `checkpoint.provide` out of `member`. Moving to a server assigns the
  server's bot a role `checkpoint` with only that right on the top layer.
- **J8** The new command line keeps device and authority keys in the system keyring, and in a
  file readable only by its owner where there is none, saying so.
- **J9** The order of the parts below.
- **J10** The old GUI (`gui/`) is deleted with design-1; step 4 starts anew.
- **J11** A history file remembers the server address once a move begins; while its end is open,
  only a move to the same server, and only that server's answer, settles it.
- **J12** A new copy after a server restored an old backup takes over the own batches that never
  got a position and submits them again; events only the server lost are shown as lost, never
  resubmitted by themselves.

- **J13** A `pattern` is an optional `^`, an I-Regexp, and an optional `$`, searched as JSON
  Schema does; with an anchor, no `|` outside parentheses.
- **J14** New code `resolved-invalid`, with the pointer of the first mismatch, for a resolution
  that does not match `resolved.schema.json`; judged with the rules of consistency (rejects
  `layer.configured` and a snapshot; for a personal layer J5 applies).

- **J15** `Slots` is marked `tighten: add`: a lower layer fills a slot no layer above fills; a
  filled slot stays fixed, its params change only in their directions.
- **J16** A plugin's resolved form carries the params its layer states; defaults are written out
  only where the merge takes the resolved form because the upper value is absent.
  `params-invalid` judges the stated params with every default written out.
- **J17** `tighten` and `default` are found through `properties`, `patternProperties`,
  `additionalProperties` (where neither names the key), `prefixItems`, `items`, followed
  through `$ref` and `allOf`; a `default` also in `then`/`else` by whether the value matches
  `if`. Never through `anyOf`, `oneOf`, `not`, `dependentSchemas`.
- **J18** Outside a character class, `^` and `$` stand only as the leading and trailing
  anchor; the characters are written `\^` and `[$]`.
- **J19** A `$ref` names a schema only at a place the 2020-12 keywords holding schemas reach;
  `#/definitions/x` is outside the profile.
- **J20** Judging a personal layer's `layer.configured` does not resolve its plugin names;
  they are resolved per ticket with the layers of its path.

## Tried out (2026-12-22)

- `wasmparser` 0.263: `WasmFeatures::WASM2` holds neither threads nor relaxed SIMD; a shared
  memory fails validation.
- `jsonschema` 0.61.2: `{"$ref": "#"}` compiles and accepts everything (another implementation
  may loop); a lookahead `(?!a)` is accepted (dialect differs from I-Regexp); a remote `$ref`
  fails without network; formats are either all asserted or none, custom ones only while all
  are asserted, so hone overrides every built-in format but `date` and `date-time`.

## Parts, in order

Each part: a `concept:` and a `docs(spec):` commit where needed, then `feat:` commits; each
commit builds and passes on its own.

1. Configuration and packages.
2. The rule host on wasmtime (the Extism ABI provided by hone, fuel only in the plugin's module,
   fixed clock and seed, `query`) and `hone/core` built as WebAssembly; suite `rules`; a new
   tenant adopts `hone/core`.
3. Tickets, workflow, exceptions, snapshots and additions.
4. Documents, discussion, sources, sessions, changes.
5. Checkpoints (J1, J7), moving tickets (`Effect::Move`), the open verdicts after a move.
6. Checks over a working copy, language plugins, the check `api`; suite `checks`.
7. The new command line `hone` and MCP on `hone-node`, replacing `hone-next`; J8, J11, J12.
8. Deleting design-1: `hone-core`, `hone-cli`, `hone-server-design-1`, `hone-mcp` of design-1,
   `schemas/design-1`, `gui/`.

## Part 1: configuration and packages

### Commits

1. `concept:` protocol concept Sections 4 to 6, 9, and 16 (step 3 with its parts); product
   concept Sections 2, 3, 6 (J1, J3, J8, J10 to J12).
2. `docs(spec):` `history.md` (rule 25: refusing events that name missing packages),
   `identity.md` and `tenancy.md` (J4), `configuration.md` (J5, `schema-invalid`, the order of
   the checks of `layer.configured`), `data.md` (the schema profile, J6), `plugins.md`
   (manifest `params` under the profile), `tenancy.md` rule 28 and the manifest of `hone/core`
   (J7), `conformance.md` (suite `schema/`). New test cases: `schemas/tests/schema/`,
   `resolve/personal-misfit.json`, cases of the profile in `plugin/values.json`.
3. `feat:` crate `hone-configuration`: packages read from files by their tree hash, the
   manifest, module validation and kinds by exports, the schema profile, effective
   configurations, resolving with origins and conflicts; runs the suites `resolve`, `tree`,
   `schema`.
4. `feat:` `hone-node` judges `layer.configured` and `package.approved`; settings count:
   `weight`, `signatures.ssh` (`algorithm-not-allowed`), `reads`, `last-manager` by key type;
   a node waits where it lacks package files; suite `judge/configuration.json` with real
   signatures.
5. `feat:` `hone-server`: refuses events that name packages it lacks (J2) and serves content only
   to readers of a naming event (J3); a moved history carries its packages.

### Interfaces

`hone-configuration` (new, no store):

```rust
/// A package, read and checked from its files.
pub struct Package { /* manifest, configuration, plugins with kinds */ }
impl Package {
    /// Reads the package whose tree hash is `hash`, fetching listing and files through `fetch`.
    pub fn read(hash: &Hash, fetch: impl Fn(&Hash) -> Option<Vec<u8>>) -> Result<Package, Invalid>;
}

/// The configurations of the layers of a path, top first, and the packages they adopt.
pub struct Layers<'a> { pub layers: &'a [Layer<'a>], pub personal: Option<Layer<'a>>, pub packages: &'a Packages }

/// The resolved configuration with its origins and conflicts, or the codes of a failure.
pub fn resolve(layers: &Layers) -> Result<Resolution, Failure>;

/// Judges a new configuration of the lowest layer of `layers` (configuration rule 16 and the
/// rules of consistency), with the limits of the layer.
pub fn judge(layers: &Layers, limits: &Limits) -> Result<(), Failure>;
```

`hone-node`: no new public symbol beyond `Node::waiting() -> Option<Hash>`, the package a node
waits for.

### Rules to decide while building (listed in the report)

- The order of the checks of `layer.configured`: schema, `setting-misplaced`, `reads-invalid`,
  then per package in the order of its name `package-invalid`, `dependency-missing`,
  `package-unapproved`, `capability-forbidden`, `omit-without-target`; then
  `package-conflict`, `plugin-unknown`, `plugin-kind`, `params-invalid`, `schema-invalid`,
  `loosens`, `definition-missing`, `order-cycle`, `label-taken`, `extension-taken`,
  `last-manager`.
- A personal layer that adopts a package with plugins is `package-unapproved`: nothing approves
  for a layer that hangs nowhere.
- Events in a personal layer count the `weight` of the top layer.
- A `$ref` cycle that does not pass through a keyword descending into the instance makes a
  schema invalid.
- Until part 2, a new tenant adopts no package.
