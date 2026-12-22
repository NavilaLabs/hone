# Identity

Level: Reader for the formats, Node for verifying signatures. Schemas: `schemas/events/account.*.schema.json`, `schemas/events/key.*.schema.json`, `schemas/events/device.*.schema.json`, `schemas/events/authority.changed.schema.json`, `schemas/state/account.schema.json`. Test cases: `schemas/tests/payloads/`, `schemas/tests/state/`, and `schemas/tests/judge/` ([conformance](conformance.md)).

This chapter defines who acts: accounts, their SSH keys, devices and their certificates, the signatures on every event, and agents acting for a person. The envelope of an event and its position are defined in [history](history.md); rights in [tenancy](tenancy.md).

## Accounts

1. An **account** is an identity of a tenant. It has an ID ([data](data.md)), a kind, `person` or `bot`, and a name for display, a non-empty string. Rights always belong to an account.
2. An account is created by the event `account.created` in the scope `tenant`. Its payload names the kind of the new account, its name, and at least one SSH public key. Writing it needs the right `account.create`.
3. `account.renamed` changes the name. The account itself or an account with `account.manage` writes it.
4. `account.deactivated` deactivates an account, with an OPTIONAL reason; `account.reactivated` undoes it. Both need `account.manage`. An event whose `account` is deactivated at the event's position MUST be rejected with the code `account-deactivated`.
5. Whether an event was written by a person or a bot follows from the kind of its account. It is never stored on the event.

## SSH keys

6. An SSH public key is written in the OpenSSH form `<type> <base64>`, one line, without a comment. The Base64 is canonical: with padding, and the unused bits of its last character are zero. Keys are compared by their decoded blob; the type in the text MUST equal the type inside the blob. An event that names a key that is not well-formed or, for `ssh-rsa`, too short (rule 7) MUST be rejected with the code `key-invalid`.
7. The protocol knows these key types. A key of any other type MUST be rejected.

   | Key type                     | Signature algorithm used                         |
   | ---------------------------- | ------------------------------------------------ |
   | `ssh-mldsa44-ed25519`        | `ssh-mldsa44-ed25519` (hybrid, RECOMMENDED)      |
   | `ssh-ed25519`                | `ssh-ed25519`                                    |
   | `sk-ssh-ed25519@openssh.com` | `sk-ssh-ed25519@openssh.com`                     |
   | `ecdsa-sha2-nistp384`        | `ecdsa-sha2-nistp384`                            |
   | `ssh-rsa`                    | `rsa-sha2-512` only; the modulus has ≥ 3072 bits |

8. The **allowed key types** are the list `signatures.ssh` of the top layer's configuration ([configuration](configuration.md)). Without such a list, every type of rule 7 is allowed. The top layer MAY remove types (tightening); it MUST NOT add types beyond rule 7. A signature by a key whose type is not allowed at the event's position MUST be rejected with the code `algorithm-not-allowed`, also for keys registered while the type was still allowed. A configuration of the top layer that leaves no account to manage its members MUST be rejected ([tenancy](tenancy.md), rule 4).
9. `key.registered` adds a key to an account; `key.revoked` revokes it, with an OPTIONAL reason. The account itself writes them, or an account with `account.manage`. Registering a key the account already has changes nothing; revoking one that is not registered to the account MUST be rejected with the code `key-unregistered`. Deactivating an account and revoking a key MUST leave the top layer managed ([tenancy](tenancy.md), rule 4). A key is valid for an account from the position of its registration (or of `account.created`) until the position of its revocation.
10. One key MAY be registered to one account only. Registering a key that is registered to another account and not revoked MUST be rejected with the code `key-taken`.

## Authority and devices

11. Every tenant has an **authority key**, an Ed25519 public key (RFC 8032) named in the event that creates the tenant ([history](history.md)). `authority.changed` replaces it; it carries the signature of the current authority key.
12. A **device** is a node that writes events for one account. It has an ID and an Ed25519 key pair of its own. A device belongs to exactly one account.
13. A device asks to act for an account with `device.requested`, naming the device, the account, and the device's public key. The event is signed with the new device key and with an SSH key of the account, which confirms that the device acts for the account.
14. `device.certified` names a requested device with its account and its public key, and carries the signature of the authority key: that is the device's **certificate**. Account and key MUST equal those of the device's `device.requested`, otherwise the certificate MUST be rejected with the code `certificate-mismatch`. A device ID is requested once: a second `device.requested` with the same device ID MUST be rejected with the code `device-taken`. A device is valid from the position of its certificate until the position of its revocation. A certificate does not expire. `tenant.created`, which carries the authority's signature, is both the request and the certificate of its first device ([tenancy](tenancy.md)).
15. `device.revoked` revokes a device, with an OPTIONAL reason. The device's account writes it, or an account with `account.manage`. Events the device signed that are positioned before the revocation stay valid; events positioned after it MUST be rejected with the code `device-revoked`, whenever they were signed.

## Signatures

16. Every event carries the member `signatures`, an object with these members, each `{ "algorithm": …, "value": … }`:
    - `device` (REQUIRED): algorithm `ed25519`, the signature of the writing device.
    - `account`: the SSHSIG of an SSH key of the event's account. REQUIRED for events of weight (rules 19 to 21) and for `device.requested`.
    - `authority`: algorithm `ed25519`, the signature of the authority key. REQUIRED for `device.certified` and `authority.changed`.
17. The **signed message** is the UTF-8 bytes of the canonical form ([data](data.md)) of the event without its member `signatures`. The position of an event is not part of it.
18. Signature values:
    1. `ed25519`: the 64-byte signature of RFC 8032 over the signed message, in Base64 (RFC 4648, Section 4, with padding).
    2. `account`: the binary SSHSIG blob of OpenSSH (`PROTOCOL.sshsig`), in Base64, over the signed message, with the namespace `hone` and the hash algorithm `sha512`. Its `algorithm` is the key type. A signature of a `sk-ssh-ed25519@openssh.com` key verifies only when its flags say that a person was present (bit 0, the touch of the key). The public key inside the blob MUST be a key valid for the event's account at the event's position (rule 9), otherwise the event MUST be rejected with the code `key-unknown`.

## Verifying an event

19. A node verifies every event at its position, before any other rule judges it. The event MUST be rejected when:
    1. a signature it carries does not verify, or the `authority` signature its type requires is missing: `signature-invalid`; an event whose device was never requested has no key to verify it with: `device-unknown`;
    2. the device is not certified at the position, except for its own `device.requested`: `device-unknown`;
    3. the device is revoked at the position: `device-revoked`;
    4. the device belongs to another account than the event's `account`: `device-foreign`;
    5. an event of weight lacks the `account` signature: `account-signature-missing`;
    6. a signature uses a key type not allowed at the position: `algorithm-not-allowed`;
    7. the account is deactivated at the position: `account-deactivated`.
20. **Events of weight** carry the `account` signature in addition to the device's. They are:
    - granting or using an exception,
    - approving a document, the code of a working copy, or a variant, requesting changes, choosing a variant, and setting a document's status,
    - a statement that a step is done,
    - changing roles, role assignments, members, or groups,
    - changing a layer's configuration,
    - deleting a scope, moving a layer or project, and moving a ticket to another project,
    - creating, deactivating, or reactivating an account, registering or revoking a key, requesting, certifying, or revoking a device, and changing the authority key.

    Each chapter marks the event types that are of weight.

21. A layer MAY name further event types as of weight in its configuration (`weight`), for the events of its subtree. It MUST NOT remove any.

## Agents

22. An agent acts on behalf of a person, through a device of that person. An event an agent wrote names it in the member `agent`: `{ "product": …, "model"?: … }`, two non-empty strings. The event's `account` is the person.
23. An agent never holds an SSH key. An event that names an agent and is of weight MUST be rejected with the code `agent-not-allowed`, unless a chapter allows it; the only such case is a statement that a step is done where the step allows an agent to complete it ([workflow](workflow.md)), which then carries no `account` signature.
24. An event naming an agent MUST NOT grant or use an exception, whatever a layer allows.

## State

25. The **state** of an account at a position is computed from the accepted events of the scope `tenant` up to that position and matches `schemas/state/account.schema.json`:
    - `account`, `kind`, and `name`, from `account.created`, or from the account of `tenant.created`, and its latest `account.renamed`;
    - `active`: `false` from an accepted `account.deactivated` until an accepted `account.reactivated`;
    - `keys`, the keys valid for it (rule 9), in the order of their positions, those of its creation first in their order;
    - `devices`, each device requested for it and not revoked, by ID, with its `key`, its `name` where its request names one, and `certified`, whether a certificate of it counts (rule 14).

    Revoked keys and devices are left out; they stay in the history. The account's personal layer is a layer ([tenancy](tenancy.md)).

## Codes

| Code                        | Meaning                                                              |
| --------------------------- | -------------------------------------------------------------------- |
| `signature-invalid`         | A signature does not verify                                          |
| `device-unknown`            | The device is not certified                                          |
| `device-revoked`            | The device is revoked                                                |
| `device-foreign`            | The device belongs to another account than the event's               |
| `account-signature-missing` | An event of weight lacks the signature of an SSH key of its account  |
| `algorithm-not-allowed`     | A signature uses a key type that is not allowed                      |
| `account-deactivated`       | The event's account is deactivated                                   |
| `key-unknown`               | The SSH key of a signature is not valid for the event's account      |
| `key-taken`                 | A key is registered to another account                               |
| `device-taken`              | A device ID is requested a second time                               |
| `key-invalid`               | A key is not well-formed or too short                                |
| `key-unregistered`          | A key to revoke is not registered to the account                     |
| `certificate-mismatch`      | A certificate names another account or key than the device's request |
| `agent-not-allowed`         | An event names an agent where only a person may act                  |
