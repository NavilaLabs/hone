# Handover: autonomous run, part 3 — remaining spec chapters

## Why this handover
Token savings: the first session grew long. Natural phase boundary after three parts of step 10. Recommended model: Opus.

## Task
Continue autonomously on the branch `feat/step-9-10-11` (pushed, in sync with origin): step 11, the remaining chapters of `spec/` (artifacts with YAML profile and content hash: concept Sections 5–6; configuration: Section 8; gates: Section 7; plugins: Section 9), each moved out of the concept as for `spec/process-store.md` (numbered normative statements, concept keeps the reasons and points to the chapter, no rule changed). Optional rest of step 10: plugins for other languages, credentials in an OS keyring, `export`/`forget`, the MCP server reading contexts. Each part follows the skill `hone-step` (decide, concept, build, tests, commits feat/test/docs each verified alone). Every autonomous decision goes into the concept as the next Question (39 and later, "Decided without review") and into `docs/review/autonomous-decisions.md` (next number 72; next concept Question 42). Push when a part is green.

## Out of scope
- Merging, a PR, force-push. Signatures (`sig`), the WASM component model.
- Committing `.scratch/` files.
- Checking `actors` for every event (listed as open item 43; it changes decided thread/step behaviour).

## Read first
- `CLAUDE.md` (the GUI checks rule was added), `.claude/skills/hone-step/SKILL.md`.
- `docs/review/autonomous-decisions.md`: items 1–71, what was decided and what is open.
- `docs/protocol-concept.md`: Section 12 (tool layer, now with "Desktop GUI", "Approvals and condensation", Git branch sync), Section 15 Questions 35–41, Section 16 steps 10 and 11 (progress notes), and `spec/` (README, conformance, process store, replication, review).
- `.scratch/handover-autonomous-run.md`: the original task and lessons.

## Decisions made (do not reopen)
- Q35–Q41, all "decided without review": `permission-denied`; the GUI; approvals and condensation; Git branch sync; contexts (binding includes the canonical root); `module-anchors-resolve`; spec chapter by chapter.
- rust-ui has a Dioxus registry now (MIT); its components were taken, not ported (item 24).

## Open questions
- Open items for the maintainer's review: `docs/review/autonomous-decisions.md` items 43 (actors for every event), 45 (condense race, needs rustix), 53 (push retry untested), 59 (MCP and contexts).

## Lessons from earlier sessions
- A command started before `/clear` can still run (a `git stash` + `cargo test` + `stash pop` pipeline did). Check `ps` and `git stash list` at the start; never edit while a stash-verification pipeline runs.
- rustfmt rewraps code: patch with exact strings from a fresh Read, or rewrite the file.
- Synthetic `xdotool` clicks do not reach the Dioxus window on this Wayland desktop; drive a throwaway copy with `document::eval` and screenshot with `import -window` under `GDK_BACKEND=x11`.
- `FETCH_HEAD` is per worktree; use named refs.
- The full `cargo test` takes 10–25 minutes when it rebuilds: run it in the background and count `test result: ok` lines (17 for the main workspace), so a timeout is not mistaken for success.
- Automated security reviews arrive as notifications; fix in a separate `fix:` commit or list as open in the decisions file.
- The gate test suite allows at most one `error` per case: split cases by cause. Generator for plugin cases: `/tmp/.../966d3bbb-.../scratchpad/gen-anchors.sh` (throwaway; the template project lives in an older scratchpad).

## State
- Done on the branch: step 9 rest (e56c812..43a8919), GUI and `hone log` (4718101..238ed72), approvals and condensation (4a4ca96..4146b4a), Git branch sync and a condense hardening fix (016ef8d..8b36736). All checks green at 8b36736.
- Also done: contexts (9ad1783..feef31a) and the security fix binding a context to the checkout root (8950e5d..73ad402); `module-anchors-resolve` (420614b..d5c69e2); spec start with README, conformance, process store, replication, review (d17c950..a8f4931).
- Next concrete step: write `spec/artifacts.md` from concept Sections 5 and 6.
- Blockers: none.

## Conventions
- Workspace rules: `CLAUDE.md` at the repository root (`~/projects/hone`).
- This template: `~/.claude/skills/handover/references/default-template.md`. Reuse it for the next handover.
