# ADR-0007: Roles and authorization

- **Status:** Accepted
- **Date:** 2026-12-04
- **Resolves:** the pending roles item in [ADR-0004](0004-root-of-trust-roster-and-enrollment.md) (D5)

## Context

The protocol carries a namespace (tenant) from day one, and the MVP supports inviting people other
than the owner. Enterprise-grade access control (custom roles, SSO) is a later layer, so the MVP
model must be small while leaving room to grow without an API change.

## Decision

1. **Fixed roles, held in the root-signed roster** (ADR-0004):

   | Role | Can |
   |---|---|
   | `owner` | Hold a root key; approve roster changes |
   | `member` | Submit jobs and view their namespace's jobs and results |
   | `worker` | Receive and run tasks; report results |

   The coordinator has its own roster entry (its key), but it is **not** a member and can't submit
   jobs.

2. **Members can carry constraints.** A member entry may limit which job types the member can use,
   plus resource ceilings. The **restricted member** role is a member limited to built-in job types.
   It's the recommended role for a coordinator host that needs to submit jobs (ADR-0004's known gap).

3. **One authorization function.** Every check goes through
   `authorize(principal, action, resource)` in `seeker-core`, a pure function. Custom roles later
   (e.g. Cedar or a Zanzibar-style system) replace that function's implementation, not the API.

4. **Enforced in two places:**
   - **The coordinator** enforces API access: who can submit and who can see jobs and results.
   - **Workers** enforce execution: a manifest's signer must be a current member whose constraints
     allow the job (ADR-0002). A compromised coordinator therefore can't get around role checks for
     anything that runs.

5. **Invited members are in the MVP**, joining by approval with matching codes (ADR-0005).

6. **Sharing workers across namespaces is deferred.** When it comes, it needs a grant signed by
   **both** namespaces' roots (the worker's namespace offers it, and the receiving namespace trusts
   it), further limited by the worker's local policy. The protocol already keeps worker identity
   separate from namespace membership, so it can be added without a protocol change.

## Consequences

**Positive**

- Three roles cover the homelab and small-team cases, and the principle of least privilege (Saltzer
  & Schroeder, 1975) applies from the start.
- Role checks for anything that runs hold up even against a compromised coordinator.
- A clear upgrade path to custom roles and SSO.

**Negative / costs**

- No custom roles until the enterprise layer.
- Member constraints must be checked identically by the coordinator and workers. Both use the same
  `seeker-core` function, so they share one implementation.

## References

- J. Saltzer, M. Schroeder, "The Protection of Information in Computer Systems", Proc. IEEE, 1975.
- J. Cutler et al., "Cedar: A New Language for Expressive, Fast, Safe, and Analyzable
  Authorization", OOPSLA 2024.
- R. Pang et al., "Zanzibar: Google's Consistent, Global Authorization System", USENIX ATC 2019.
