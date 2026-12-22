# Handover: autonomous run, part 4 — optional rest of step 10

## Why this handover
Natural phase boundary: step 11 (the normative specification) is done. The rest of step 10 is code and design work. Recommended model: Opus.

## Task
Continue autonomously on the branch `feat/step-9-10-11` (pushed, in sync with origin) with the optional rest of step 10. Suggested order, smallest first: (1) the MCP server reads contexts (open item 59: today it keeps `--author` and `--sync-*`); (2) `export` and `forget`; (3) credentials in an OS keyring; (4) language plugins for other languages next to the Rust `module-anchors-resolve`. Each part follows the skill `hone-step`: decide, concept, build, tests, then feat/test/docs commits, each verified alone. Every autonomous decision goes into the concept as the next Question (42, "Decided without review") and into `docs/review/autonomous-decisions.md` (next number 78). Write normative rules into the matching `spec/` chapter, not only into the concept, because the spec now wins. Push when a part is green. Done when the four parts are built or each one is listed as open, with its reason, in the decisions file.

## Out of scope
- Merging, a PR, force-push. Signatures (`sig`), the WASM component model.
- Committing `.scratch/` files.
- Checking `actors` for every event (open item 43).
- Resolving open item 77 (the plugin input's `hash` for living artifacts and ticket records) without the maintainer.

## Read first
- `CLAUDE.md` and `.claude/skills/hone-step/SKILL.md`.
- `spec/README.md` and the chapters: every area now has a normative chapter (artifacts, gates, configuration, plugins, process store, replication, review, conformance).
- `docs/review/autonomous-decisions.md`: items 54–59 (contexts) and 72–77 (spec moves, open 77).
- `docs/protocol-concept.md`: Section 12 (tool layer, contexts, MCP) and Section 16 steps 10 and 11.
- `.scratch/handover-autonomous-run-2.md`: the previous handover.

## Decisions made (do not reopen)
- Q35–Q41, all "decided without review": `permission-denied`; the GUI; approvals and condensation; Git branch sync; contexts (a binding includes the canonical root); `module-anchors-resolve`; the spec written chapter by chapter.
- Spec moves (items 72–76): rules moved from concept Sections 5–9 into `spec/` with no rule changed. The concept keeps only the examples and the reasons, so every fact lives in one place. Readiness of a step is worded as in the concept, and no gate checks it (item 74). Generators are specified but not built: a non-empty `generate` is still `manifest` (item 75).

## Open questions
- For the maintainer: items 43, 45, 53, 59, and the new item 77 (the plugin input carries `hash` for every artifact, although only `decided` artifacts have a content hash).

## Lessons from earlier sessions
- The auto-mode classifier refused a commit with a `Co-Authored-By` line. The global `CLAUDE.md` forbids attribution, so commit without it, and run commit and push as separate commands.
- When moving rules into the spec, do not invent reasons for the concept. Keep only reasons the concept or the code already gives. Check every detail the chapter adds against the schemas and the code: item 77 came from such a check.
- A command started before `/clear` can still be running. Check `ps` and `git stash list` at the start.
- rustfmt rewraps code: patch with exact strings from a fresh Read, or rewrite the file.
- Synthetic `xdotool` clicks do not reach the Dioxus window on Wayland. Use `document::eval` on a throwaway copy, and take screenshots with `import -window` under `GDK_BACKEND=x11`.
- `FETCH_HEAD` belongs to one worktree; use named refs.
- The full `cargo test` takes 10–25 minutes when it rebuilds. Run it in the background and count the `test result: ok` lines (17 for the main workspace).
- Automated security reviews arrive as notifications. Fix in a separate `fix:` commit, or list the finding as open.
- The gate test suite allows at most one `error` per case: split cases by cause.
- Changing a table cell in the concept can make Prettier reflow the whole table. Keep cell text short enough to avoid noisy diffs.

## State
- Done: everything listed in the previous handover, plus the spec chapters artifacts (2a73ddf), gates (642eca6), configuration (7d1b8ed), and plugins (b374bc3). Step 11 is marked done in Section 16. The last code checks were green at 73ad402. Since then only docs changed, and `npm run format:check` passes.
- Next concrete step: decide how `hone mcp` takes the author and the sync peer from a context (open item 59), using the CLI code in `crates/hone-core/src/contexts.rs` as the model.
- Blockers: none.

## Conventions
- Workspace rules: `CLAUDE.md` at the repository root (`~/projects/hone`).
- Template: `~/.claude/skills/handover/references/default-template.md`. Reuse it for the next handover.
