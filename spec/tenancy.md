# Tenancy

Level: Reader for the formats and the state, Node for judging rights. Schemas: `schemas/events/tenant.*`, `layer.created`, `layer.renamed`, `layer.moved`, `layer.arrived`, `project.*`, `member.*`, `group.*`, `role.*`, and `exception.*` (`.schema.json`), and `schemas/state/layer.schema.json`. Test cases: `schemas/tests/payloads/`, `schemas/tests/state/`, and `schemas/tests/judge/` ([conformance](conformance.md)).

This chapter defines the tree of layers and projects, membership, groups, roles, rights, seeing, and exceptions. Accounts and signatures are defined in [identity](identity.md), scopes and positions in [history](history.md), the configuration a layer carries in [configuration](configuration.md).

## Tenant

1. A **tenant** is one isolated world. No reference, configuration, or event crosses tenants.
2. `tenant.created` is the first event of a tenant's history, in the scope `tenant`. The tenant has the event's ID. Its payload names the tenant's name, the protocol version, the authority key, the creating account with an ID of its own (otherwise as `account.created` does), and its first device (as `device.requested` does). It carries the signatures `device`, `account`, and `authority`; it is the only event that is valid without a certified device ([identity](identity.md)).
3. The tenant is the **top layer**; its layer ID is the tenant's ID. `tenant.created` defines the role `owner` on the top layer with every right of rule 24, `exception.grant` included, assigns it to the creating account, and makes that account a member of the top layer. `owner` is afterwards an ordinary role.
4. An event that would leave the top layer without any active account that has a valid SSH key of an allowed type ([identity](identity.md), rules 8 and 9) and holds `layer.manage-members` there MUST be rejected with the code `last-manager`. That includes deactivating an account, revoking a key, and a configuration of the top layer that removes key types ([identity](identity.md)). `tenant.created` at a later position than an accepted one MUST be rejected with the code `tenant-exists`.

## Layers and projects

5. Layers form a tree below the top layer. Every event of rules 5 to 22 except `project-key.claimed` is written in the scope of a layer or project, `layer/<layer>` ([history](history.md)), and concerns that layer; its payload does not name it again. `layer.created`, in the scope of the parent layer, creates a layer below it, with a name; it needs `layer.create` on the parent. `layer.renamed`, in the layer's scope, changes the name and needs `layer.configure` on the layer. `layer.renamed` in the scope of a project and `project.renamed` in the scope of a layer that is no project MUST be rejected with the code `scope-mismatch`.
6. A **project** is a leaf of the tree: no layer or project hangs below it, and an event that would hang one below it MUST be rejected (`project-leaf`). `project.created`, in the scope of a layer, creates a project at that layer, with a name; it needs `project.create` on that layer. A project has no **key** until it takes one. `project.renamed`, in the project's layer scope `layer/<project>`, changes the name, or takes a key claimed for the project (`project-key-unclaimed`), its first one or another, and needs `layer.configure` on the project.

   `project-key.claimed`, in the scope `tenant`, gives a key to a project: it names the `key`, a name ([data](data.md)), and the ID of the `project`. It needs `project-key.claim`, which counts only on the top layer (rule 25), because the scope `tenant` does not tell who may create a project at a layer. A key is claimed once in a tenant (`project-key-taken`) and belongs to its project for good, whether the project uses it, takes another key, does not exist, or is deleted: a displayed key such as `webshop#42` thereby never means two things. Every account sees every key, but not the name of a project it may not read.

   A writer MUST submit `project.created` before it submits a claim for the project, from the same device, so that the claim gets the later position ([history](history.md), rule 8). Every account reads a claim, so an earlier one would reveal the project's ID while another event can still take it ([history](history.md), rule 9), and the key would be lost. No node checks this, and a claim for a project that does not exist is accepted, because not every node can read whether it exists.

7. A project has configuration, members, groups, and roles like a layer, and it is the only node of the tree that owns data: tickets, documents, questions, and their history.
8. Moving a layer or project L to another parent writes two events, each judged by what its own side reads ([history](history.md), rule 16):
   - `layer.moved`, in the scope of L's parent, names L as `layer`, the new parent as `parent`, and a REQUIRED `reason`. It needs `layer.create` (for a layer) or `project.create` (for a project) on the parent. L MUST be a child of the parent, not deleted, whose `layer.moved` has not counted yet (`layer-unknown`), and `parent` MUST be another layer (`layer-same`).
   - `layer.arrived`, in the scope of the new parent, names L as `layer`, its `kind`, `layer` or `project`, and the old parent as `from`. It needs `layer.create` (for a layer) or `project.create` (for a project) on the new parent. The new parent MUST NOT be a project (`project-leaf`), and L MUST NOT lie on its path (`layer-cycle`).

   Both are events of weight. Where the old parent lies on the new parent's path, `layer.arrived` MUST follow an accepted `layer.moved` of L to the new parent, with no other `layer.arrived` of L between them, and `kind` MUST be L's kind (`move-missing`); elsewhere the store checks the same before it completes the move. The move **completes** at the position of such an arrival: from then on L hangs below the new parent, and the paths of L and of everything below it change ([history](history.md), rule 22). Until then L keeps its old path. A move of a deleted project does not complete. A move that does not complete stays visible, as [tickets](tickets.md), rule 24, describes for tickets; the next move of L that completes settles every earlier arrival of L. Moving changes which layers apply to new tickets; running tickets keep their snapshot ([configuration](configuration.md)).

9. The **path** of a layer or project is the sequence of layers from the top layer down to it, itself included.

## Personal layers

10. Every account has a **personal layer**. Its layer ID is the account's ID. It holds configuration only, no members, groups, roles, or data, and it hangs nowhere in the tree: an event in its scope other than `layer.configured` or an extension event MUST be rejected with the code `scope-mismatch`.
11. Only its account changes the configuration of its personal layer; that needs no right and is an event of weight like every configuration change.
12. A personal layer applies to the tickets its account starts and nowhere else ([configuration](configuration.md)).

## Members

13. `member.added`, in the scope of a layer or project, makes an account a member of it; `member.removed` ends that membership. Both need `layer.manage-members` there and are events of weight. Adding an account that the same layer added and did not remove since MUST be rejected (`member-exists`), removing one that it did not add or removed since MUST be rejected (`member-unknown`).
14. Membership covers the subtree: an account is a **member** of a layer or project when it was added there or at any layer of its path and not removed there since. `member.removed` ends only the membership added at the same layer; a membership from above cannot be removed below.

## Groups

15. `group.set` defines a group at the layer or project of its scope, or replaces its accounts: a name and a list of account IDs. `group.removed` removes a group the same layer defined (`group-unknown`). Both need `layer.manage-members` and are events of weight.
16. A group applies to the layer that defines it and everything below. A lower layer MUST NOT define a group with the name of a group of its path (`group-defined-above`).
17. A group grants nothing by itself. An account in a group holds the group's roles only where it is a member (rule 14).

## Roles and rights

18. A **right** is a qualified name `<object>.<action>` of the list in rule 24, or an extension `x-<name>` ([data](data.md)). The core judges the rights of rule 24; it never interprets an extension right, which rule plugins MAY read.
19. `role.defined` defines a role at the layer or project of its scope: a name and a list of rights. It replaces the rights of a role the same layer defined earlier. `role.removed` removes a role the same layer defined (`role-unknown`). A lower layer MUST NOT define a role with the name of a role of its path (`role-defined-above`). The role `account` (rule 23) MUST be defined only by the top layer and MUST contain only rights that count only there (rule 25); any other `role.defined` of it MUST be rejected with the code `account-role-invalid`, also where the top layer defines the role.
20. `role.restricted` takes rights away from a role that a layer above defines (`role-unknown`), for the layer that writes it and everything below. It never adds a right. It replaces what the same layer took away from the role before; an empty list takes nothing away.
21. `role.assigned` assigns a role of the path (`role-unknown`) to an account or a group of the path (`group-unknown`); an assignment that the same layer made and did not take back MUST NOT be made again (`assignment-exists`). `role.unassigned` takes back an assignment the same layer made (`assignment-unknown`). Both need `layer.manage-members`.
22. The events of rules 19 to 21 need `layer.manage-members` at the layer that writes them and are events of weight.
23. **Holding a right.** At a position, an account holds right R on a layer or project X when it is a member of X (rule 14) and a layer Y of the path of X assigns it, directly or through a group it belongs to, a role whose rights include R after every `role.restricted` written for that role at the layers from the role's defining layer down to X. Every account that is a member of X also holds the role named `member` if a layer of the path defines it. Every account, member or not, holds the role named `account` on the top layer if the top layer defines it. An assignment or restriction that names a role, or an assignment that names a group, that no layer of the path of X defines at the position gives and takes nothing; it counts again from the position at which a layer of the path defines it. Rights always count as they are at the event's position; they are never frozen with a ticket.
24. The rights the core judges:

| Right                         | Allows                                                                                            |
| ----------------------------- | ------------------------------------------------------------------------------------------------- |
| `account.create`              | Creating an account                                                                               |
| `account.manage`              | Registering and revoking other accounts' keys and devices, deactivating and reactivating accounts |
| `layer.read`                  | Reading a layer that is not on one's own path                                                     |
| `layer.create`                | Creating a layer below                                                                            |
| `layer.configure`             | Changing a layer's configuration, renaming and moving it                                          |
| `layer.manage-members`        | Managing members, groups, roles, and role assignments                                             |
| `plugin.approve`              | Approving a plugin package and its capabilities                                                   |
| `exception.grant`             | Granting an exception to the rules of a layer                                                     |
| `project.create`              | Creating a project at a layer                                                                     |
| `project.read`                | Reading a project                                                                                 |
| `project-key.claim`           | Claiming a key for a project                                                                      |
| `ticket.create`               | Starting a ticket                                                                                 |
| `ticket.edit`                 | Changing a ticket's title, description, fields, status, and relations                             |
| `ticket.move`                 | Moving a ticket to another project                                                                |
| `ticket.extend`               | Adding steps, checks, or required fields to a single ticket                                       |
| `ticket.switch-profile`       | Switching a running ticket to another profile                                                     |
| `ticket.update-configuration` | Switching a running ticket to the current configuration                                           |
| `time.record`                 | Recording time                                                                                    |
| `step.complete`               | Stating that a step is done                                                                       |
| `step.skip`                   | Skipping a step                                                                                   |
| `variant.approve`             | Approving or rejecting a variant                                                                  |
| `document.create`             | Creating a document                                                                               |
| `document.edit`               | Editing a document                                                                                |
| `document.approve`            | Approving a document or requesting changes, and setting a binding status                          |
| `comment.write`               | Opening, answering, resolving, and reopening comment threads                                      |
| `question.ask`                | Asking and answering questions                                                                    |
| `question.move`               | Moving a question to another holder                                                               |
| `page.copy`                   | Keeping a copy of a web page                                                                      |
| `session.write`               | Storing and continuing a ticket's sessions                                                        |
| `change.record`               | Recording changes and their reasons                                                               |
| `code.approve`                | Approving the code of a working copy or requesting changes to it                                  |
| `check.record`                | Recording the result of a check over a working copy                                               |
| `scope.delete`                | Deleting a scope                                                                                  |
| `checkpoint.provide`          | Providing checkpoints to nodes that join after a deletion ([history](history.md))                 |

25. `account.create`, `account.manage`, `project-key.claim`, and `checkpoint.provide` count only on the top layer.
26. `exception.grant` counts only where it is assigned: an account holds it for the rules a layer L set when a role containing it is assigned to the account (directly or through a group) by L itself. An assignment at a lower layer never gives it, and the role `member` MUST NOT contain it (`member-grants-exceptions`).
27. An event that needs a right the account does not hold at the event's position MUST be rejected with the code `right-missing`, naming the right.
28. **Default.** The package `hone/core` suggests the role `member` with every right of rule 24 except `exception.grant`, `project-key.claim`, and `checkpoint.provide`, the role `account` with `project-key.claim`, and the role `checkpoint` with `checkpoint.provide`, for the node that provides checkpoints ([history](history.md), rule 21). When a tenant is created, the top layer adopts `hone/core` and defines `member` and `account` with `role.defined`, in the events after `tenant.created` ([configuration](configuration.md)). The top layer MAY change or remove them; lower layers only restrict `member` (rule 20).

## Seeing

29. `project.read` on a project allows reading its scope and every scope below it ([history](history.md)). There is no visibility below a project: work that only some may see belongs to a project of its own.
30. Every account MAY read the scope `tenant`, the scope of the top layer, and the scope of every personal layer: judging an event needs the accounts and the rights of the tenant, and judging a ticket's snapshot the personal layer of the account that created the ticket. Every member of a layer or project MAY read the scopes of the layers of its path, because judging an event needs their members, groups, and roles. Reading the scope of any other layer needs `layer.read` there.
31. A project MAY name other projects of the tenant whose scopes its rules read ([configuration](configuration.md)). Every member of the naming project SHOULD hold `project.read` on each named project; a node that cannot read one of them cannot judge the naming project's events and takes their verdicts from a checkpoint ([history](history.md), rule 21).
32. Revoking a right to read stops new content, never content already delivered.

## Exceptions

33. An **exception** loosens a value of one ticket's configuration for that ticket or one of its steps: a value of the ticket's snapshot or of an addition to it ([configuration](configuration.md)). It never grants a right.
34. `exception.granted`, in the ticket's scope, names OPTIONALLY the step, the value as a JSON Pointer (RFC 6901) into the ticket's configuration with its new value, a layer, the account that may use it, and a reason. The layer MUST be the origin of the value or a layer of the origin's `above` ([configuration](configuration.md)); a value without an origin cannot be loosened (`exception-without-origin`). The grant needs `exception.grant` for that layer (rule 26); for a personal layer, its account holds it.
35. `exception.used` names one or more granted exceptions, which MUST name the same ticket, step, pointer, value, and account (`exception-mismatch`). Only that account writes it, and each grant is used only once (`exception-used`). Together the grants MUST name the origin's layer and every layer of its `above` whose value is stricter than the new value under the value's direction (`exception-incomplete`). Example: Acme sets two approvals, team A three; going down to two needs a grant for team A, going down to one grants for team A and Acme. From its position until the ticket's next snapshot, the new value counts for the named ticket, or only for the named step; a later snapshot ends it ([configuration](configuration.md)).
36. Granting and using are events of weight. An event that names an agent MUST NOT grant or use an exception ([identity](identity.md)).

## State

37. The **state** of a layer, project, or personal layer at a position is computed from the accepted events up to that position and matches `schemas/state/layer.schema.json`:
    - `layer` and `kind`: `tenant` for the top layer, `layer`, `project`, or `personal`;
    - `name`, absent for a personal layer; for a project `key`, the one its latest `project.renamed` with a key names, absent before one;
    - `parent`, absent for the top layer and a personal layer: the layer whose `layer.created` or `project.created` created it, or the new parent of the latest move that completed (rule 8);
    - `leaving`, the `parent` of a `layer.moved` of it that counts and whose move did not complete, and `arrivals`, the layers in whose scopes accepted `layer.arrived` of it stand after its latest completed move whose moves did not complete, in the order of their positions; both are absent where there is none;
    - for the top layer, `protocol`, from `tenant.created` and the latest `protocol.changed` ([history](history.md)), and `authority`, from `tenant.created` and the latest `authority.changed` ([identity](identity.md)), and `project-keys`, every claimed key with its project (rule 6);
    - `configuration`, that of its latest accepted `layer.configured`, the empty object before one ([configuration](configuration.md));
    - except for a personal layer: `members`, the accounts it added and did not remove since, sorted; `groups`, each group it defines with the accounts of its latest `group.set`; `roles`, each role it defines with the rights of its latest `role.defined`; `restrictions`, for each role, the rights of its latest `role.restricted` of the role where that list is not empty; and `assignments`, the assignments it made and did not take back, each `{ role, account }` or `{ role, group }`, sorted by role, then those to accounts before those to groups, each by its account or group.

    A deleted project ([history](history.md), rule 19) keeps only `layer`, `kind`, `key` where it has one, and `parent`, and has `deleted`, `true`.

    `tenant.created` counts as defining `owner` with every right of rule 24, assigning it to the creating account, and adding that account as a member. An assignment, restriction, or group stays in the state of its layer when the role or group it names is no longer defined (rule 23). The children of a layer, its path, memberships from above, and the rights an account holds are computed, never stored.

## Codes

| Code                       | Meaning                                                                                                   |
| -------------------------- | --------------------------------------------------------------------------------------------------------- |
| `tenant-exists`            | A second event creates the tenant                                                                         |
| `last-manager`             | No active account with a key of an allowed type would hold `layer.manage-members` on the top layer        |
| `project-leaf`             | A layer or project would hang below a project                                                             |
| `project-key-taken`        | A project key is claimed that is claimed already                                                          |
| `project-key-unclaimed`    | A project takes a key that is not claimed for it                                                          |
| `layer-unknown`            | A move names a layer or project that is not a child of the scope's layer or is deleted                    |
| `layer-same`               | A move names the parent the layer or project hangs below                                                  |
| `layer-cycle`              | A layer or project would hang below itself or a layer below it                                            |
| `member-exists`            | An account is added as a member where the same layer added it                                             |
| `member-unknown`           | A membership is removed that the same layer did not add                                                   |
| `group-defined-above`      | A group has the name of a group of the path                                                               |
| `group-unknown`            | A group is removed that the layer does not define, or assigned that the path does not                     |
| `role-defined-above`       | A role has the name of a role of the path                                                                 |
| `role-unknown`             | A role is removed that the layer does not define, or restricted or assigned that the path does not define |
| `account-role-invalid`     | The role `account` is defined below the top layer or contains a right that does not count only there      |
| `member-grants-exceptions` | The role `member` contains `exception.grant`                                                              |
| `right-missing`            | The account does not hold the right the event needs                                                       |
| `exception-without-origin` | An exception loosens a value without an origin                                                            |
| `exception-mismatch`       | Grants used together name different tickets, steps, pointers, values, or accounts                         |
| `exception-used`           | A grant is used by another account or a second time                                                       |
| `exception-incomplete`     | The grants used do not name every layer whose value is stricter                                           |

`move-missing` ([tickets](tickets.md)) and `assignment-exists` and `assignment-unknown` ([workflow](workflow.md)) apply here as well.
