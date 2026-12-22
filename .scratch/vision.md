# hone: target picture

Draft from the question round of 2026-12-13. Deliberately ignores how hone is built today.

## What hone is

A full project management system for software teams working with AI agents: tickets, steps,
documents, knowledge, and the reasons behind code. It is an open protocol with a reference
implementation. It works standalone and syncs with existing ticket systems.

## Who it is for

Everyone: a single developer, a small team, a large company. hone is free to use, without a
commercial edition.

hone starts loose and can be tightened step by step: pre-checks and post-checks, built-in
rules, permissions, layers. Nothing is enforced until someone configures it.

A single developer can use hone next to Jira or GitHub without the rest of the team; the
whole team can adopt it later.

## Principles

1. **Own ticket system, many connections.** hone has a complete ticket system of its own.
   Jira, GitHub, and any other system are connectors that sync whatever they can represent.
   One hone ticket can be linked to several external tickets at once.
2. **Share only what you choose.** When the rest of the team works elsewhere, by default only
   comments and status go out. Steps, notes, and agent sessions stay in hone.
3. **Layers.** Any number of nested layers (for example group, department, team, person).
   Each layer may only tighten what the layers above set, never loosen it. Whoever needs more
   must get it from the layer that set the limit: as an exception for one ticket or step,
   granted by someone that layer named, in an elevated mode, with a reason, visible in the
   history (comparison C8). Applies to workflows, permissions, and agent documents
   (AGENTS.md, skills, agent profiles).
4. **Workflows without programming.** Common cases (order, parallel, skip, go back,
   fallback) are plain configuration. Custom logic and checks are WebAssembly plugins.
   There is only this one mechanism: built-in checks are standard plugins shipped with hone,
   switched on and off like any other. The protocol knows nothing about Git; the
   implementation hands a plugin the facts it needs (for example "is the work committed").
5. **Knowledge belongs to the project.** Documents live at project level; a ticket refers to
   the documents created or used in it. Context, sources, and references can be anything:
   documents, code, comments, answered questions, URLs, summaries of web research.
   - For a URL, hone keeps a plain-text copy of the page as it was when used, with the date
     and the passage that was relied on marked.
   - Web research is a normal project document with all its sources, marked as summarized by
     an agent.
   - Where a document is stored is set per document kind: either in hone (locally for a single
     user, on the server for a team) or in the repository, never both. Repository documents
     are treated like code: edited within a step, landing as a file change.
   - When several tickets work on the same repository document or the same code, hone warns.
     It does not block unless a check is switched on. Contradictions in content are for the
     review to catch.
6. **Templates decide their own strictness.** A template is either a loose starting point or a
   strict form that checks can verify. A document kind can also be immutable once accepted
   (for example an ADR): it is never edited again, only superseded by a new one ("superseded
   by ADR 12"), so "what applied when" follows by itself.
7. **Nothing is lost.** Every action is recorded. Undoing a change is itself a new entry. No
   reset of a whole ticket to an earlier point.
8. **Works alone without a server.** A single user runs hone on their machine. A central
   server (Docker) comes in once several people collaborate; then it is real-time.
9. **Offline:** read and edit (text, comments, notes). Completing a step needs the server,
   because permissions and checks are decided in one place.
10. **Login via SSH.** Company login (SSO) can be added later as an extension.
11. **Permissions cover acting and seeing.** Rules say who may do what and who may see what
    (for example a security ticket with its sessions and documents visible only to the
    security team). Without rules everyone may do and see everything.

## Agents

- No agent runs on the server. Every user connects their own local agent (Claude Code or any
  other).
- What is shared is the **session context**: conversation, decisions, open questions, touched
  files. The session belongs to the ticket. Anyone allowed to work on the ticket can continue
  it with their own agent.
- An agent always acts on behalf of the human using it. History shows both ("Claude Code for
  Ben").
- Whether an agent may complete a step alone is set per step in the workflow.
- Agent questions always go to the person using the agent. The answer goes into the shared
  context.
- Only a human moves a question on: to a person, a role (for example product owner), or a
  shared project-wide list. The agent may suggest a target ("suggested: product owner"); the
  human confirms it with one action or picks another. Neither the agent nor the workflow moves
  a question by itself, so the person who moves it has first judged whether it is needed and
  correctly put. Typical case: a question comes up during implementation but changes
  user-facing behavior, so the product owner must decide.
- A question carries its ticket, step, who asked it, the assumption currently in effect, and a
  priority. The priority is taken from the ticket by default; whoever holds the question can
  change it. So a product owner with many open questions can sort them.
- While a moved question is open, the workflow decides what happens. Default: work continues
  with a visibly marked assumption; if the answer differs, the affected part is reopened.
- Automation without a human (for example an automatic review step) is not part of the
  protocol, but possible as an extension: a bot user with its own permissions, like a CI
  server.

## Reasons behind code

- The reason is recorded **at the moment of the change**, for exactly the pieces changed in
  that go, across any lines and files. It belongs to a hone **change**: which files, which
  pieces of text before and after, by whom, when, in which step. A reason never belongs to a
  commit; the protocol knows no commits and works the same with any version control or none.
- A change is anchored by content, not by line number: the changed text, a few lines around
  it, and the file state it was made on. Line numbers are worked out anew whenever someone
  looks:
  - A later change recorded in hone (a line inserted above) shifts the anchor exactly.
  - A change made outside hone (pulled from a colleague) is followed by comparing the old and
    new file state, as `git blame` does; usually reliable.
  - Text rewritten heavily or moved to another file outside hone may not be found again. hone
    then shows "assignment uncertain" or "reason no longer found, was here: ...", never
    guesses silently. The reason itself stays in the history.
  - The protocol defines what is stored for an anchor. How a client finds the lines again is
    up to the product, so two clients may differ in hard cases. Checks such as "agent changes
    need a reason" apply at the moment of the change, before anything has shifted.
- An agent change automatically carries references: session, step, sources (comment,
  document, answered question) and, where allowed, the full session. A written reason is
  optional. For humans everything is optional. A workflow can tighten this (for example
  "agent changes need a written reason").
- When a later change touches the same line, its reason is shown on top; earlier reasons are
  never lost and stay directly visible below it ("+1 earlier reason", expandable), because a
  new reason often adds to an old one rather than replacing it. Whoever writes the new reason
  may mark it as "replaces" or "adds to" the earlier one; unmarked means neither is claimed.
  A workflow can make the mark mandatory.
- **Product:** linking changes to commits. The implementation matches a change to commits by
  the content of the changed text, not by line numbers or commit hash, so the link survives
  shifted lines, rebase, and squash, and one change can land in several commits. It shows
  views such as "all reasons in this commit". An optional one-line marker in the commit
  message (`Hone: #42/implementation`) is a fallback and can be switched off per project.
- Result: for any line of code, hone shows whether a human or an agent wrote it, and why.

## Architecture and infrastructure

Services, databases, queues, and where they run. Extracted automatically where the project
already describes it (Docker Compose, Terraform, Kubernetes), completed by hand. Shown in
cartogram together with the code graph, so one sees which code runs where and which parts of
the infrastructure a ticket touches.

## Code graph

All of these, roughly in this order:

1. Which code a ticket touches or will touch.
2. Architecture rules as checks ("module A must not use B").
3. Measurements over time (complexity, coupling).
4. Overview of how the code fits together.

Everything is visualized with cartogram, for everyone: newcomers who need an overview as well
as experienced developers who want to see which modules a ticket touches and how they relate.

## Extensions

- Plugins are shared by their authors (file or link). A central catalog may come later.
- A plugin can do nothing beyond what hone hands it. Anything more (internet, files outside the
  project) is declared visibly and must be allowed by someone with the right permission. Layers
  can forbid it entirely (for example "no plugin may reach the internet").
- Everything is extensible: checks and step logic, connectors to ticket systems, code graph
  extractors for more languages, document kinds and GUI views, login methods. Only checks and
  step logic belong to the protocol; the rest extends the product.

## Protocol versus product

- **Protocol:** data formats and the server interface. Anyone can build their own client.
- **Product:** CLI (reference implementation), GUI, code graph extractors, connectors to Jira
  and GitHub.

Agents are split:

- **Protocol:** the shared session context, an agent as actor on behalf of a human in the
  history, questions (moving them on, priority), reasons and their sources, the layering of agent
  documents, and the per-step rule whether an agent may complete a step.
- **Product:** the agents themselves, connecting a concrete agent (Claude Code or another),
  translating its own session format into the shared one, and the agent panel in the GUI.

## Steps and profiles

- A **step** is a reusable building block (for example "Review" with its checks), defined once
  and used in many profiles.
- A **profile** is a sequence of steps for a kind of ticket (for example "Bugfix": reproduce,
  fix, review).
- A ticket can switch its profile midway. Completed steps stay in the history.
- A single ticket can get an extra step on the spot, if permissions allow. This is recorded in
  the history.
- Several people on one step: the step defines when it is done (for example "2 of 3 must
  approve"). Default: when everyone says done.
- Work outside hone (for example designing interfaces in the IDE): the step is the frame in
  hone (start, context, questions, checks, end); the work happens in the IDE. hone opens the
  IDE at the right state, hands the step context to the local agent, and shows the working
  state while the step runs, even before a commit. Whether a step may only complete once the
  work is committed is up to the users: a standard check they can switch on.
- **Variants**, for anything (code, documents, diagrams): a step can hold several variants
  side by side, also in the code graph. Two people writing a new document each are simply two
  variants; when one starts something another is already writing in the same step, hone asks
  "join or own variant?". In the end one variant is chosen, by the step's approval rule. Parts
  of rejected variants can be taken over, with their origin recorded. Rejected variants stay
  as "rejected, because ..." and become project knowledge.
- **Editing the same existing document together** happens live. Offline edits merge on
  reconnect; real contradictions (both changed the same sentence) show both versions and ask.
- Changing a profile affects only new tickets. Running tickets keep their version unless
  someone deliberately switches a single ticket.

## GUI (product)

Calm, readable. Everything is reachable by keyboard with standard shortcuts; the mouse works as
well. Scratchpad reachable from
everywhere, private until shared, convertible into a ticket or project document with one
action. Step view: context left, editor middle, agent and history right. Agent questions
appear one at a time with everything needed to answer them.

## Open points

- What exactly syncs per connector (which fields, comment threads, assignee, custom fields).
- How the session context of different agent products is stored in one shared form.
