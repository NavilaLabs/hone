# Handover: step 3 of Section 16, part 1 (configuration and packages), commits 4 and 5

## Why this handover
Change of machine at a natural boundary: commits 1 to 3 of part 1 are made and pushed; `hone-node` and `hone-server` come next. Recommended model: Opus.

## Task
On branch `concept/redesign` in the hone repository, build commits 4 and 5 of part 1 as `.scratch/judge-design.md` describes, following the skill `hone-step` from its step 5. Commit 4 (`feat:`): `hone-node` judges `layer.configured` and `package.approved` through `hone-configuration` (`judge`, `judge_approval`), counts the settings (`weight`, `signatures.ssh` with `algorithm-not-allowed`, `reads`, `last-manager` by key type, J4), waits where it lacks package files (`Node::waiting() -> Option<Hash>`), and passes a new suite `schemas/tests/judge/configuration.json` with real signatures. Commit 5 (`feat:`): `hone-server` refuses events naming packages it lacks (J2, `spec/history.md` rule 25 item 15), serves content only to readers of a naming event (J3), and a moved history carries its packages. Done: both commits built, every check of `CLAUDE.md` passes, the report (planned commits, coverage, changes to committed files, numbered rules decided while building) is given, new decisions recorded in `.scratch/comparison.md`, commits made after an explicit yes. Then write the next handover.

## Out of scope
- Parts 2 to 8 (rule host, tickets, documents, checkpoints, checks, command line, deleting design-1).
- The GUI redesign (step 4) and extending `schemas/design-1/`.
- Changing `~/projects/es-dcb` or `~/projects/anagraph`.
- The root `README.md` (line 33 names `crates/hone-server` for `hone serve`); the user knows.
- A shared session format; sharing a single object.

## Read first
- `.scratch/judge-design.md`: approved design, J1 to J20, part 1 with its commits and interfaces.
- `.scratch/comparison.md`, section "Step 3, part 1": J15 to J20 and build-time rules B1 to B12 (list them in the report again; the user has not reviewed B1 to B12 yet).
- `crates/hone-configuration/src/lib.rs` and `judge.rs`: the public interface (`Package`, `Tree`, `Schema`, `Layers`, `resolve`, `judge`, `judge_approval`, `Context`, `Standing`, `Failure`, `Code`).
- `crates/hone-node/src/judge.rs`, `tenant.rs`, `layers.rs`: `layer.configured` and `package.approved` are `undecided_type`; `writer()` is where `signatures.ssh` and `weight` count; `stays_managed`/`is_managed` for J4.
- `crates/hone-server/src/routes.rs` (content routes), `crates/hone-store/src/departure.rs` (content moving with a history): J2, J3.
- `spec/configuration.md` rules 4 to 6 and 16, `spec/identity.md` rule 8, `spec/tenancy.md` rule 4, `spec/plugins.md` rules 14 to 19, `spec/history.md` rule 25.

## Decisions made (do not reopen)
- J1 to J14: see `.scratch/judge-design.md` (checkpoints by the server's bot, store refuses events naming missing packages, content only to readers, `last-manager` by allowed key type, personal layer left out whole at pointer `""`, strict schema profile, `checkpoint` role, keyring, order of parts, GUI deleted in part 8, history remembers server address, resubmitting after restore, `pattern` anchors, `resolved-invalid`). All user.
- J15 `Slots` is `tighten: add`: a lower layer fills a slot no layer above fills. User; asymmetry with the root rule was the reason.
- J16 Param defaults are written out only where the merge takes a plugin because nothing above set it; lower layers state only what they change. User; otherwise every tightened param had to be repeated.
- J17 `tighten`/`default` through properties, patternProperties, additionalProperties, prefixItems, items, `$ref`, `allOf`; defaults also through `then`/`else` by `if`. User; directions must not depend on the value.
- J18 Inside a pattern `^`/`$` only as anchors (`\^`, `[$]`). User; other tools read them as anchors.
- J19 `$ref` only to schema places of 2020-12 keywords. User.
- J20 A personal layer's plugin names are resolved per ticket, not when it is configured. User.
- All decisions of earlier handovers stand (SQLite per tenant, signed requests without tokens, the store never interprets events, refusal before a position only for what the writer may not write, fresh signature to move a history, one way to a server, design-1 stays until the new command line covers tickets and documents).

## Open questions
- Security finding, first thing to settle: `Shape::write_defaults` (`crates/hone-configuration/src/shape.rs`) recurses without end for a parameter schema like `{"type":"object","properties":{"a":{"$ref":"#","default":{}}}}`, so every node judging an adoption crashes. Ask the user how to fix it (reject statically as `package-invalid`, stop writing defaults inside written defaults, or cap the depth), then fix it in a commit before commits 4 and 5.
- B1 to B12 in `.scratch/comparison.md` are build-time rules the user has not confirmed; present them in the report of part 1.
- J5 for consistency failures has a unit test (`crates/hone-configuration/tests/judge.rs`) but no `resolve` case; add one in part 3 with snapshots.
- Until part 2, a new tenant adopts no package; `hone-next` writes no `hone/core` adoption.

## Lessons from earlier sessions
- Start a question with what stays the same for the person using hone, then the internal difference in plain words; never imply a feature is removed.
- Do not call something "your decision" unless the user made it; mark build-time decisions as such.
- No Claude attribution lines in commits or pull requests: the user's `CLAUDE.md` overrides the harness.
- Writing code reveals spec gaps (J15 to J20 came from building the merge): ask a short round instead of deciding.
- `jsonschema` translates `pattern` from ECMA-262 itself: hone translates I-Regexp to ECMA (only `.` differs) and strips every `format` but `date`/`date-time`, which it renames to its own checks. Never rely on the library for profile checks (`{"$ref":"#"}`, lookahead, draft-07 `$schema` all pass its meta-validation).
- A test that passes first time needs a mutation to prove it compares (done for the resolve suite).
- Never open a history file directly while a store has it open (SQLite drops locks).
- A partial view answers `Undecided`, never rejects.
- Tests that depend on time: wait for a condition, do not sleep.
- `bash .scratch/check.sh` runs everything; a cold build takes over 10 minutes, so run it in the background.
- The shell is zsh: quote globs.

## State
- Done: commits 1 to 3 of part 1 (`concept:`, `docs(spec):` with suites `schema/` and new resolve cases, `feat:` crate `hone-configuration` passing suites `schema`, `tree`, `resolve` plus unit tests for packages and judging). Pushed on `concept/redesign`. `.scratch/` lives on branch `scratch` (force-added there only; it stays in `.gitignore`).
- Not done: commits 4 and 5 of part 1.
- Next concrete step: add `hone-configuration` to `hone-node`, replace `undecided_type` for `layer.configured` and `package.approved` in `crates/hone-node/src/judge.rs`, and write `schemas/tests/judge/configuration.json`.
- Blockers: none. Disk was 91 % full with `target/` at 119 GB; `cargo clean` is the user's call.

## Conventions
- Workspace rules: `CLAUDE.md` in the project and the user's global `CLAUDE.md`.
- Files in English, chat in German, terse. Code, commits, and security notes written normally.
- Commit only after an explicit yes, with `git commit -s`. Push only when asked.
- Do not spawn agents unless the user asks. Never send personal or project details to outside services.
- Questions with AskUserQuestion: plain German, one concrete example each, recommended option first, cost named, at most four per round.
- List every rule decided while building in the report and in `.scratch/comparison.md`.
- Template: `~/.claude/skills/handover/references/default-template.md`.
- On another machine: `git fetch && git worktree add ../hone-scratch scratch` and copy or link its `.scratch/` into the working tree (it is ignored there).
