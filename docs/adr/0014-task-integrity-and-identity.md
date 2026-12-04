# ADR-0014: Task integrity and identity

- **Status:** Accepted
- **Date:** 2026-12-04
- **Extends:** the signed result in [ADR-0011](0011-liveness-and-task-lifecycle.md), section 5

## Context

The submitter signs a job once (ADR-0002), but a job can have millions of tasks, and each task has
its own settings (e.g. a tile's pixel rectangle). If only the job is signed, a compromised
coordinator can change a task's settings, move a result from one task to another, or reuse an old
result.

Signing each task separately costs one signature per task. That grows with every job and is too slow
with keys held in hardware (TPM, Secure Enclave, a phone).

## Decision

### 1. One hash covers all of a job's tasks

- The client builds a hash tree over the job's task specs (RFC 6962 style). The signed job carries
  the tree's top hash and the number of tasks.
- Each task assignment carries the task spec plus a short proof that it belongs to that hash: about
  log₂(n) hashes, e.g. 20 for a million tasks.
- The worker checks the proof against the signed job before running the task.
- Cost: **one signature per job**, whatever its size.

### 2. IDs the coordinator can't fake

- **Job ID** = the hash of the signed job's bytes.
- Every job includes a **random value** (at least 128 bits), so submitting the same job twice gives
  two different IDs. This prevents results from an earlier run counting for a later one.
- **Task ID** = (job ID, task index).
- The coordinator assigns **attempt IDs and fencing tokens**. They're only for bookkeeping
  (ADR-0011), and the signed result names them.
- The coordinator learns which device is calling from its TLS key
  ([ADR-0016](0016-tls-identity-and-swappable-security.md)), never from a field in the request.

### 3. What a signed result names

Job ID, task index, attempt ID, fencing token, the resource option used
([ADR-0015](0015-resource-options.md)), and the output (hash, size, media type). The client checks
every result against the job it signed and the roster.

| Attack by the coordinator | Why it fails |
|---|---|
| Change a task's settings | The proof no longer matches the signed job |
| Return task 5's result as task 7 | The signed result names task 5 |
| Reuse a result from another job | The job ID differs |
| Reuse a result from an earlier run of the same job | The random value gives each run its own job ID |
| Invent a job | It needs a member's key |

### 4. Known limit: a dishonest worker

A worker in the roster can return a wrong result and sign it. A signature proves who computed a
result, not that it's correct. **This is accepted for now**, because all workers share one trust
domain (ADR-0008, section 6).

Built so it can be closed later without a redesign:

- Results are stored per attempt, not per task, so several results for one task can sit side by
  side.
- Deciding whether a task is done goes through one core function. Today its rule is "the first valid
  result wins". A later rule, such as "run some tasks twice and compare", replaces that function and
  adds one field to the signed job.

## Consequences

**Positive**

- A compromised coordinator can't change, move or reuse task results.
- Signing cost doesn't grow with the number of tasks.

**Negative / costs**

- Every assignment carries a proof, and every client must build the hash tree.
- A worker in the roster can still return wrong results (section 4).

## References

- R. Merkle, "A Digital Signature Based on a Conventional Encryption Function", CRYPTO 1987.
- RFC 6962 and RFC 9162 (Certificate Transparency hash trees and proofs).
- D. P. Anderson, "BOINC: A System for Public-Resource Computing and Storage", Grid 2004 (running
  tasks more than once and comparing).
- L. Sarmenta, "Sabotage-Tolerance Mechanisms for Volunteer Computing Systems", Future Generation
  Computer Systems, 2002.
