# Handover: autonomous run — rest of step 9, desktop GUI, step 10, step 11

## Why this handover
Natural phase boundary: step 9 (reference server) is done; the user is away and wants an autonomous run on a feature branch. Recommended model: Opus.

## Task
Work autonomously on the branch `feat/step-9-10-11` (created from `main`), in this order:
(1) Rest of step 9: a planted file in a shared folder that hone may not read (EACCES/EPERM) must no longer abort the sync. Skip it and report it. The user decided this.
(2) A desktop GUI in a new crate (suggested name `hone-gui`): Dioxus desktop for Windows and Linux. It talks to hone only through the CLI (`hone … --json`), never by linking `hone-core`. It uses a feature-based architecture (one module per feature, such as tickets, threads, steps, sync, server). Components come from rust-ui (https://rust-ui.com/docs/components), ported to Dioxus RSX with the same Tailwind v4 classes. The design is in `.scratch/desgin/` (git-ignored, local only): `hone-design-system/tokens.json`, `patterns.md`, `components/`, `hone-mockups/{html,png,source,README.md}`.
(3) The rest of step 10 (concept Section 16): condensation and approvals, contexts and credentials, the Git branch as a shared folder, the language plugin `module-anchors-resolve`, and further tool-layer pieces.
(4) Step 11: turn the concept into the normative specification in `spec/`.
Done when each part follows the skill `hone-step` (smoke-test, decide, write the concept, build, tests, commits). The four checks of `CLAUDE.md` pass on every commit. Every autonomous decision is recorded. The branch is pushed.

## Out of scope
- Merging into `main`, opening a PR, force-pushing. The user chose "branch only, no PR".
- Reopening Questions 1 to 34 without writing the change into the review list.
- Signatures (`sig` stays reserved), the WASM component model.
- Committing the design files from `.scratch/`. They stay local; derived assets that are needed (tokens as CSS) may be committed.

## Read first
- `CLAUDE.md`: project rules, invariants (untrusted paths: check the opened file), test rules, commit split.
- `.claude/skills/hone-step/SKILL.md`: the order of a step.
- `docs/protocol-concept.md`: Section 4 (replication, server transport, Question 34), Section 12 (tool layer: sync, reference server, contexts), Section 16 (steps), Section 15 (Questions 1 to 34).
- `crates/hone-cli/src/{main.rs,process.rs}`: every command and its `--json` output, which the GUI parses.
- `.scratch/desgin/hone-mockups/README.md` and `hone-design-system/patterns.md`: screens and design rules.

## Decisions made (do not reopen)
- GUI: Dioxus desktop, with rust-ui components ported, because rust-ui currently supports only Leptos (Dioxus support is planned). Record which components were ported.
- GUI ↔ hone only through the CLI with `--json`, as the user asked. The JSON output is the GUI's interface, so a change to it is a breaking change.
- Autonomous decisions go into the concept as usual (Questions 35 and later, each marked "decided without review"), and also as an ordered list with alternatives into `docs/review/autonomous-decisions.md`. Reason: CLAUDE.md forbids inventing protocol rules unasked, so the user must be able to review each one.
- Git: feature branch `feat/step-9-10-11`, push regularly when a part is green. No PR, no merge, no force-push.
- Priority if time runs short: rest of 9, GUI, 10, 11.
- A planted unreadable file in a shared folder is skipped and reported (code: decide which one and write it down; `unsafe-path` would stretch its meaning, so a new code such as `unreadable` is the clean split).
- Question 34 plus a later addition: the server binds a device to the identity of its first stored event (`identity-mismatch`). A computer handed over under the same OS account needs a new device ID.
- All earlier decisions in concept Section 15.

## Open questions
- None to ask. The user is away; decide and record.

## Lessons from earlier sessions
- A shared folder and request data are untrusted: check the opened handle (`log::open_below`), not only the path. Security reviews found symlink races, hard links, dangling links, FIFOs, and device squatting.
- Smoke-test every new dependency inside and outside a tokio runtime. reqwest's async client runs on a thread of its own with its own runtime, because a nested `block_on` panics.
- Mutation checks: confirm the mutated line actually changed (rustfmt splits lines, so a `sed` can silently miss). Mutate a security property in both directions.
- Generated fixtures: Prettier reformats JSON (run `npm run format`). Generators are throwaway scripts outside the repository. Compute expected values independently (`jq -cS`, `sha256sum`).
- Commit split feat/test/docs, each verified alone with `git stash push --keep-index --include-untracked`. Be careful: an edit made during the stash (the user changed `.gitignore`) made `stash pop` fail once. Check `git status` after every pop.
- The user changed `.gitignore` (added `.scratch`). This is the user's change; commit it on the branch as its own commit or leave it.
- Untrusted text must not reach the terminal raw (`printable` in `hone-cli`). Server messages too.
- The full `cargo test` can take more than 10 minutes on this machine when it rebuilds. Use `run_in_background` instead of a 600 s timeout.
- On a usage limit, the turn ends; it resumes when the harness sends the reset message. Do not repeat work that is already done; check `git log` first.

## State
- Done: step 9 complete. Commits up to `82c921c` on `main`: concept Question 34, `hone-server`, `hone sync --server [--watch]`, `hone mcp --sync-server`, append cases, HTTP tests, device binding. All four checks pass. `main` is 10 commits ahead of `origin/main`, not pushed. Uncommitted: the user's `.gitignore` line `.scratch`.
- Next concrete step: `git switch -c feat/step-9-10-11`, then the unreadable-file fix of step 9 (`log::open_below` and its callers in `crates/hone-core/src/{log,replication}.rs`).
- Blockers: none.

## Conventions
- Workspace rules: `CLAUDE.md` at the repository root (`~/projects/hone`); a step follows the skill `hone-step`.
- This template: `~/.claude/skills/handover/references/default-template.md`. Reuse it for the next handover.
