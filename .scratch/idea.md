# hone

everything in "" is something i did not find the right words for

An open, extensible protocol for local-first, multiplayer project management,
knowledge and context management and software design for developing software in
the age of AI.

hone is targeting any size of teams. a flexible, enforcable protocol.

- sync tickets from/to github and jira (fully integrated: title, description,
  comment threads, assignee, status, and other fields) or any other "ticket platform".
  the hone ticket system should be pretty "source-agnostic", syncable, but also
  standalone usable.
- workflows fully up to the users. it should be possible that everyone can do
  everything and also restriction actions via pre configure permissions and roles
- tickets gets worked on in steps. what these steps are, is pre configured and
  resuable in profiles
- the protocol is designed to be used with a central server so everything is
  real-time, hostable via docker, most likely event sourced.
- steps can be secured with checks which can be wasm compiled code (extism)
- step workflow is full customizable (just wasm or some kind of language?)
- steps can choose their next step based on wasm
- steps can be parallel by different people and/or multiple users on one step
- steps can be started condionally. so when a step ends and the next step(s) can
  be "valid" or "invalid" and be skipped or left out. one parallel step can be
  "invalid" while the other is "valid" or both "valid". it can skip to the next
  or a fallback, or a step before, or just do nothing until resolved.
  it is fully up to how the step workflow is defined.
- templates for documents

## Code graph extractor

- extractors for many programming languages to extract symbols, signatures, relations
- used for measurments
- visualized by [cartogram](https://github.com/NavilaLabs/cartogram)
- also architecture and infrastructure

## CLI

- the only tool to communitate directly with the protocol

## MCP over cli

## GUI

- goes beyond hone protocol
- uses cli
- views
  - settings
    - ide to open in it
    - connect to github or jira
  - steps and profiles
  - scratchpad (can be text, diagram, or whatever) can be opened from everywhere
  - ticket list
  - ticket
    - steps
    - current steps
    - step
      - left: context and knowledge documents and code references
      - middle: editor
      - right: agent and history
      - agent can critisise, ask questions, read and write directly in code
    - use of [cartogram](https://github.com/NavilaLabs/cartogram) to visualize code
    - open "tasks" (e.g. open questions in code, open checks, ...)
    - when an agent has questions a view or popup opens to ask one question at a
      time and to provide any needed conext, knowledge, code, summaries, web researches,
      file, whatever is needed to answer the question best.
    - comment threads
    - history like git but for any action in the process of the ticket (like zed's delta)
  - architecture and infrastructure
- calm and clean, readable ui, no overwhelming bullshit. everything is usable and
  navigatable via keyboard. standardized keyboard shortcuts
- agents should be sharable, so anyone can continue the work without having to
  start from scratch
- keeping track of why an agent coded a something (agent decision, showing
  context: e.g. threads, ...), know what a human wrote and what was written by
  an agent
- agent document managemant (AGENT.md, skills, agents, and so on)
-

## Concept

### Users

- authenticated via ssh
- users have roles and permissions

### Roles

- roles have permissions

### Permissions

- what a role or user can do

### Tickets

### Steps

#### Checks

#### Profiles

### Documents

Documents can be freely defined

### Extensibility

Every aspect above is designed to be extensible. For example if you need to
enforce a certain behaviour
