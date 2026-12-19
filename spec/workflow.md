# Workflow

Level: Reader for the formats and the state; Node for judging workflow events. Schemas: `schemas/events/step.*`, `variant.*`, and `ticket.profile-switched` (`.schema.json`), the parts `steps`, `profiles`, `select`, `required-steps`, and `slots` of `schemas/config/layer.schema.json` and `resolved.schema.json`, and the parts `profile`, `steps`, and `variants` of `schemas/state/ticket.schema.json`. Test cases: `schemas/tests/payloads/` and `schemas/tests/state/` ([conformance](conformance.md)).

This chapter defines steps, profiles and their selection, the order of steps, rounds and statements that a step is done, skipping, assignment, and variants. Tickets are defined in [tickets](tickets.md), the configuration of a ticket in [configuration](configuration.md), slots and plugins in [plugins](plugins.md), and the parameters and codes of the standard plugins of `hone/core` in [standard plugins](standard-plugins.md).

## Steps

1. `steps` in a layer's configuration maps a step name to its **definition**. Lower layers add definitions; inside a definition from above, they may change only the values marked with `tighten` (`schemas/config/layer.schema.json`). A definition has:
   - `title`: what people see; fixed.
   - `works`: the roles whose members work on the step, a non-empty list of role names; fixed. A step names roles, never accounts.
   - `inputs`: the document kinds the step reads; `ticket` stands for the ticket itself. `outputs`: the document kinds it produces; `ticket` is not allowed there. `requires`: further steps that come before it. All three are fixed, default empty.
   - `checks`: `before-start` and `before-complete`, each a map from a label to a plugin with its parameters, a rule or a check over a working copy ([plugins](plugins.md)); marked `tighten: add`, so lower layers add checks and never remove one.
   - `done`: the parameters of the done rule (rule 23) for this step, default empty. They are merged over the parameters of the slot `done` and judged by the directions the plugin's manifest names ([configuration](configuration.md), rule 14; [plugins](plugins.md)).
   - `outcomes`: a map from an outcome name to `{ next }`, the step that follows that outcome; fixed. The name `done` is reserved for completing in the normal order and is not an outcome of this map.
   - `skip`: `allowed`, marked `tighten: false`, default `true`, and `reason`, `optional` or `required`, marked with the order `optional`, `required`, default `optional`.
   - `reject`: `reason`, whether choosing a variant needs a reason for the variants it rejects (rule 30), `optional` or `required`, marked with the order `optional`, `required`, default `required`.
   - `agent-completes`: whether an agent may state that the step is done, marked `tighten: false`, default `false`.

## Profiles and selection

2. `profiles` maps a profile name to `{ title, steps }`. `steps` maps a step name to `{ required }`, a boolean marked `tighten: true`, default `false`; it is marked `tighten: add`, so lower layers add steps to a profile from above and make optional steps required. A title is fixed.
3. `required-steps` lists steps every ticket of the layer's subtree has, whatever its profile; lower layers add entries.
4. The **steps of a ticket** at a position are the steps of its profile, the entries of `required-steps`, and the steps its additions bring ([configuration](configuration.md)), as its configuration holds them. A step of a ticket is **required** when its profile marks it required or `required-steps` names it; every other step of the ticket is optional. A ticket without a profile has only the required steps.
5. `select` is a list of **selection rules**, marked `tighten: add`, so the rules of a layer above come first. A rule is `{ when, profile }`: `when` maps field names ([tickets](tickets.md)) to a value or a list of values, and is OPTIONAL. A rule **matches** a ticket when every field it names has a value, and that value equals the value of the rule, or one of the entries of the list, compared as data ([data](data.md)). A rule without `when` matches every ticket, so a layer sets its default as its last rule. `when` MUST NOT name `profile`.
6. The profile a ticket is to have is that of the first rule of `select` that matches its fields; when no rule matches, it has none. This is the behaviour of the standard plugin of the slot `select`, which a layer may replace ([plugins](plugins.md)).

## Consistency

7. A name that the configuration uses MUST be defined in it:
   - every step of a profile, of `required-steps`, of `requires`, and of the `next` of an outcome in `steps`;
   - every profile of `select` in `profiles`;
   - every field of `when` in `fields`, unless it is a standard field ([tickets](tickets.md));
   - every document kind of `inputs` and `outputs` in `kinds` ([documents](documents.md)), except `ticket` in `inputs`.

   Roles are not checked here; a role of `works` that no layer defines leaves a step on which nobody works.

8. **Order.** Among the steps of a ticket, a step A **comes before** a step B when B names A in `requires`, or when an entry of B's `inputs` is an entry of A's `outputs`; and a step comes before every step that a step after it comes before. A name of `requires` that is not a step of the ticket is ignored. A step MUST NOT come before itself, among the steps of every profile together with `required-steps`, and among the steps of every ticket (`order-cycle`).
9. Rules 7 and 8 judge `layer.configured`, against the resolution of the layers above together with the new effective configuration ([configuration](configuration.md)); `ticket.extended`, against the ticket's configuration with the addition; and `ticket.configured`, against the resolution it states. A violation of rule 7 is rejected with the code `definition-missing`, naming the pointer. A layer's configuration that becomes inconsistent through a later event of a layer above is reported when a ticket is resolved, where the snapshot is then rejected.

## The profile of a ticket

10. `ticket.submitted` names the profile the ticket gets, OPTIONALLY: none where no rule matches. The profile MUST be a profile of the ticket's configuration (`profile-unknown`), and the plugin of `select` judges that it is the one rule 6 gives for the ticket's fields at the event's position (`profile-mismatch`). Later changes of fields do not change the profile.
11. `ticket.profile-switched`, in the ticket's scope, switches a submitted ticket to another profile of its configuration, with an OPTIONAL reason. It needs `ticket.switch-profile` on the project. The profile MUST be a profile of the ticket's configuration (`profile-unknown`) and differ from the ticket's profile (`profile-same`). It is not judged by `select`. Steps of both profiles keep their rounds; rounds of steps that are no longer steps of the ticket stay in the state and count for nothing.
12. A draft has no profile and no steps. `ticket.profile-switched` and every event `step.*` and `variant.*` MUST be written for a submitted ticket (`ticket-draft`), is judged by the ticket's configuration (`configuration-missing`), and MUST name a step of the ticket (`step-unknown`) where it names a step.

## Working on a step

13. An account **works on** a step of a ticket at a position when it holds one of the step's roles of `works` in the ticket's project ([tenancy](tenancy.md)) (`role-missing`), and, where accounts are assigned to the step in the ticket, it is one of them (`not-assigned`).
14. `step.assigned` assigns an account to a step of a ticket, `step.unassigned` removes it; both in the ticket's scope. They need `ticket.edit` on the project, except that an account that holds `step.complete` and one of the step's roles assigns or removes itself without it. Assigning an account that is assigned is rejected (`assignment-exists`), removing one that is not is rejected (`assignment-unknown`). An assignment holds for every round. Assigning does not check the account's roles; rule 13 checks them when it works on the step.

## Rounds

15. `step.started`, in the ticket's scope, starts a step: it opens the step's next **round**, numbered from 1 per step and ticket. It names the step and OPTIONALLY the hash of the working copy it is about, which checks of the step compare with recorded results ([plugins](plugins.md)). It needs `step.complete` on the project, and the account MUST work on the step (rule 13). A step with an open round cannot start (`round-open`). The plugins of `next` and of `before-start`, and every check of the step's `checks.before-start`, judge it (rule 22).
16. A round is **open** from its start until the step completes in it (rule 18) or is skipped (rule 20); then it is **closed**.
17. `step.stated`, in the ticket's scope, states that its account is done with a step. It names the step, the round, OPTIONALLY an outcome, and OPTIONALLY the hash of the working copy it is about, as `step.started` does; without an outcome the outcome is `done`. It needs `step.complete` on the project, the account MUST work on the step (rule 13), and it is an event of weight ([identity](identity.md)). It MUST name a round of the step that was opened (`round-unknown`) and is open (`round-closed`); an account states once per round (`stated-twice`); the outcome MUST be `done` or an outcome of the step (`outcome-unknown`). Where the event names an agent, the step MUST allow agents to complete it (`agent-not-allowed`); such a statement carries no `account` signature ([identity](identity.md)). The plugin of `fields` judges it ([tickets](tickets.md)), then the plugin of `done` (rule 23).
18. The step **completes** at the statement whose accepted verdict carries the result of `done` that it completes the step, with the outcome that result names ([history](history.md)). Before such a verdict is accepted, every check of the step's `checks.before-complete` and the plugin of `variants` judge the statement (rule 30); a statement any of them rejects is rejected as a whole. Completing closes the round.
19. A step is **sent back** by its completion with an outcome other than `done`: the outcome's `next` names the step that follows. Going back opens no round by itself; the target starts again with `step.started`, in a new round, and earlier rounds stay in the history.

## Skipping

20. `step.skipped`, in the ticket's scope, skips a step, with an OPTIONAL reason. It needs `step.skip` on the project. The step MUST allow skipping (`skip-forbidden`); where the step requires a reason, it MUST name one (`reason-missing`). It closes the step's open round; without an open round it records a round of its own, opened and closed by the skip. Skipping a step a layer forbids to skip needs an exception ([tenancy](tenancy.md)).

## The standard order

21. A step of a ticket is **settled** at a position when its latest round closed with the outcome `done` or by a skip, and since that closing:
    - no completion sent the work back over it: a completion of a step X with an outcome whose `next` is T sends back T, X, and every step that T comes before and that comes before X;
    - no answer that differs from its assumption was given to a question that arose in the ticket and names the step ([discussion](discussion.md), rule 20);
    - where the step's `done` sets `current` and the round closed by a completion, the step has not changed since completion ([discussion](discussion.md), rule 5).
22. The standard plugin of `next` accepts a `step.started` of a step B when B is not settled and either every required step of the ticket that comes before B is settled, or B is the `next` of an outcome of a completion after B's latest round, or at any position when B has none. Optional steps hold up nothing. The standard plugins of `before-start` and `before-complete` judge only the recorded results of checks ([plugins](plugins.md), rule 36). A layer may replace any of them ([standard plugins](standard-plugins.md)).
23. The **done rule** is the plugin of the slot `done`, with the step's `done` of the ticket's configuration as parameters. Its result for an accepted statement is either nothing, or that the statement completes the step with an outcome ([plugins](plugins.md)). Without a plugin in `done`, every accepted statement completes the step with its outcome. The standard plugin decides, for a statement in a round:
    - a statement with an outcome other than `done` completes the step with that outcome;
    - otherwise, with accounts assigned to the step, the statement completes the step with `done` when every assigned account has stated `done` in the round;
    - otherwise, with nobody assigned, the statement completes the step with `done`.

## Variants

24. A **variant** is one of several alternatives in a step of a ticket. `variant.created`, in the ticket's scope, names the variant's ID, the step, and a title; it needs `step.complete` on the project, the account MUST work on the step (rule 13), and the step MUST have an open round (`round-missing`). An ID already given to a variant is rejected (`entry-taken`).
25. What belongs to a variant (documents, changes) names the variant's ID in its own events ([documents](documents.md), [changes](changes.md)). Who writes into a variant is not recorded as a member of it.
26. A variant is **open** until it is chosen or rejected. `variant.chosen`, in the ticket's scope, chooses a variant: the variant becomes **chosen**, and every other variant of the step that is not rejected becomes **rejected**. It names the variant, OPTIONALLY a reason that holds for every variant it rejects, and OPTIONALLY `reasons`, a map from the ID of a variant it rejects to a reason of its own, which takes the place of the common one. It needs `variant.approve` on the project and is an event of weight ([identity](identity.md)).
27. The chosen variant MUST be a variant of the ticket (`entry-unknown`) that is not rejected (`variant-rejected`); every key of `reasons` MUST be a variant the event rejects (`entry-unknown`).
28. A variant created after a choice is open; another choice settles it again.
29. A variant is approved by choosing it ([discussion](discussion.md), rule 3). A check of the step, such as `hone/core/approvals` ([standard plugins](standard-plugins.md)), may require approvals of the documents of the step before it completes.
30. The standard plugin of `variants`:
    - rejects a completing statement (rule 18) of a step with two or more variants that are not rejected (`variant-choice-missing`); a step without variants or with one needs no choice;
    - rejects a `variant.chosen` that rejects at least one variant without a reason for it, where the step's `reject.reason` is `required` (`reason-missing`).

## Facts

31. A fact from the machine, such as "the work is committed", is part of the recorded result of a check over a working copy ([plugins](plugins.md)). Whether a step needs a fact is a check of its `checks` that a layer adds, whose parameters turn an unwanted value into a finding.

## Slots

32. The **slots** of the process configuration, `slots` in a layer's configuration, map the name of a rule slot to the plugin that fills it, with its parameters. Their full form is defined in [plugins](plugins.md); the plugins of `hone/core` fill every slot ([configuration](configuration.md)). The slots of this chapter and the events they judge:

    | Slot              | Judges                                                                                     | Result                                    |
    | ----------------- | ------------------------------------------------------------------------------------------ | ----------------------------------------- |
    | `select`          | `ticket.submitted`                                                                         | none                                      |
    | `next`            | `step.started`                                                                             | none                                      |
    | `before-start`    | `step.started`, and each check over a working copy of `checks.before-start`                | none                                      |
    | `done`            | `step.stated`                                                                              | whether it completes, and with an outcome |
    | `before-complete` | a completing `step.stated`, for each check over a working copy of `checks.before-complete` | none                                      |
    | `variants`        | a completing `step.stated`, and `variant.chosen`                                           | none                                      |

## State

33. The state of a ticket ([tickets](tickets.md)) holds, computed from the accepted events of its scope and their verdicts:
    - `profile`, the profile named by its `ticket.submitted` or its latest `ticket.profile-switched`, absent when it has none;
    - `steps`, a map from the name of every step with an assignment or a round to `assigned`, the IDs of the accounts assigned, sorted, and `rounds`, in their order; a round holds `statements`, each `{ account, outcome }` in the order of their positions, and, once closed, either `outcome`, the outcome the step completed with, or `skipped`, with the skip's `reason` where it names one;
    - `variants`, a map from the ID of every variant to its `step`, `title`, `status` (`open`, `chosen`, or `rejected`), and for a rejected variant with a reason, its `reason`.

    Whether a step is settled, may start, or changed since completion is computed, never stored.

## Codes

| Code                     | Meaning                                                                 |
| ------------------------ | ----------------------------------------------------------------------- |
| `definition-missing`     | The configuration uses a name it does not define                        |
| `order-cycle`            | A step comes before itself                                              |
| `profile-unknown`        | A profile that the ticket's configuration does not define               |
| `profile-mismatch`       | A submission names another profile than the selection gives             |
| `profile-same`           | A switch names the ticket's profile                                     |
| `step-unknown`           | A step that is not a step of the ticket                                 |
| `role-missing`           | The account holds none of the step's roles                              |
| `not-assigned`           | The step has assigned accounts and the account is not one of them       |
| `assignment-exists`      | A step or role assignment is made that exists                           |
| `assignment-unknown`     | A step or role assignment is taken back that does not exist             |
| `round-open`             | A step starts while a round of it is open                               |
| `round-unknown`          | A statement names a round that was never opened                         |
| `round-closed`           | A statement names a round that is closed                                |
| `round-missing`          | A variant is created in a step without an open round                    |
| `stated-twice`           | An account states twice in one round                                    |
| `outcome-unknown`        | An outcome that the step does not define                                |
| `skip-forbidden`         | A step is skipped that may not be skipped                               |
| `reason-missing`         | A skip, a rejection, or a change without a reason where one is required |
| `variant-rejected`       | A rejected variant is chosen                                            |
| `variant-choice-missing` | A step completes with two or more variants not rejected                 |
| `ticket-draft`           | An event that needs a submitted ticket is written for a draft           |
