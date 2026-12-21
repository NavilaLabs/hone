---
name: hone-step
description: Run one step of the concept's Section 16, or decide and specify a part of the protocol or product, from reading to approved commits. Use when a task or handover names a step of Section 16 or asks to design or build a part of hone.
---

# hone step

A step turns an open part of hone into decided text and working code. The rules in `CLAUDE.md` apply throughout; this skill gives the order. Nothing is committed before the user approves it.

## 1. Read

Read the concept sections and specification chapters the step touches, the decisions in `.scratch/comparison.md`, and the code involved. Done when you can name every format, rule, and error the step adds or changes, and every rule that is still open.

For each rule, check that every node that judges it can read what it needs (`spec/history.md`, rule 16). A rule only some nodes can check is an open question, not a detail.

## 2. Try out dependencies

For every new dependency or runtime behaviour the step relies on, write a tiny program in the scratchpad and run it: errors, limits, behaviour inside a tokio runtime. Done when every behaviour the design assumes was observed, not read.

## 3. Ask

List every open rule, including small ones, and ask with AskUserQuestion in rounds of at most four, numbered. Each question:

- names one concrete situation in plain language, as an example,
- puts the recommended option first, marked "(Recommended)": the cleanest and most powerful design, with its cost named but not deciding,
- says when an option stretches the meaning of an existing term, and recommends the clean split,
- points out a field that another field already implies, and recommends dropping it.

Answer a counter-question honestly, with evidence, then ask again. If writing reveals a gap later, stop and ask a short follow-up. Done when every listed rule has an answer.

## 4. Show the design

Show the design in chat: interfaces, formats, what is deleted, and the order of commits, each of which builds. Wait for approval before writing Rust.

## 5. Build

Change the concept, then the specification, schemas, and test cases as `spec/conformance.md` prescribes, then the code. Note every rule you decide on the way; ask when it changes behaviour others rely on. Done when the checks of `CLAUDE.md` pass and every test case behaves as its section "Tests and fixtures" requires.

## 6. Report, then commit

Report before committing: the planned commits, what the tests cover and what they do not, every change to committed files, and every rule decided while building, numbered. Record the decisions in `.scratch/comparison.md`. Commit only after an explicit yes, split as `CLAUDE.md` says, each commit passing on its own. Then offer a handover with the skill `handover`.
