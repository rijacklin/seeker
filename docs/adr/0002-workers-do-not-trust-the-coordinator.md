# ADR-0002: Workers do not trust the coordinator

- **Status:** Accepted. Its open question is resolved by
  [ADR-0004](0004-root-of-trust-roster-and-enrollment.md).
- **Date:** 2026-12-04

## Context

Every distributed compute system exists to make many machines run work on request. In most of them,
whoever controls the control plane controls the whole fleet. Attackers routinely take over exposed or
unauthenticated orchestrators, mostly for cryptomining:

- Tesla's Kubernetes console (2018, reported by RedLock)
- Hadoop YARN's unauthenticated job-submission API (2018)
- Docker remote APIs exposed on port 2375
- Ray's Jobs API, "ShadowRay" (CVE-2023-48022, 2024)

Seeker's positioning is "the most secure way to run work across heterogeneous compute", and its end
state includes data centers and, possibly, a hosted control plane. The coordinator is therefore the
highest-value target in the system, and Seeker should not depend on it being uncompromised.

## Decision

**A compromised coordinator cannot run anything a worker's owner didn't authorize.**

1. **Signed job manifests.** The submitter signs each job manifest (Ed25519). The manifest covers:
   - namespace
   - job type identity, version and hash
   - runtime and version
   - requirements and permissions
   - content hashes of every input
   - expiry
2. **The coordinator only routes.** It can schedule, delay or refuse work, but it can't forge or
   change a manifest. Fields the coordinator adds (assigned worker, attempt number, fencing token)
   sit outside the signed body.
3. **Workers verify before running anything.** A worker checks the manifest's signature against the
   namespace's trusted submitter keys, and checks each input against its content hash. Any failure
   means the task is refused and the refusal is reported.
4. **Workers enforce their owner's policy locally.** The machine's owner decides which namespaces,
   runtimes, plugin trust tiers ([ADR-0001](0001-layered-architecture-and-plugin-tiers.md)),
   permissions and isolation levels the worker accepts. The worker refuses anything else, even if the
   coordinator assigns it.
5. **Signing stays invisible.** `seeker init` and `seeker join` create a device-bound key (OS keychain
   where available; passkeys later), and the CLI/SDK sign automatically. There is nothing for the user
   to configure.
6. **Enforced from day one.** In the MVP only first-party and built-in job types exist, so turning on
   enforcement costs almost nothing.

## Consequences

**Positive**

- A compromised coordinator can at worst deny service and see metadata. It can't run code.
- A future hosted control plane becomes a selling point: the hosted service *cannot* run code on
  customer fleets.
- Content-hash binding makes the *source* of input bytes irrelevant. Peer-to-peer distribution,
  external stores and caches can be added without changing the trust model.

**Negative / costs**

- Key lifecycle has to be designed: rotation, revocation, recovering lost devices, and adding or
  removing members.
- Manifest expiry depends on reasonably synchronized clocks.
- Every protocol message carrying work must keep signed and unsigned fields strictly separated.

## Open questions

- **How do workers learn the trusted submitter keys?** If the coordinator alone distributes them, a
  compromised coordinator could insert its own key and defeat this ADR. **Proposed:** the namespace
  owner holds a root key. Its fingerprint is pinned into every worker at `seeker join` (carried in the
  invite token). Changes to membership are signed by the owner key, as a roster or append-only log
  that workers verify. Precedent: Tailscale's **Tailnet Lock**, where nodes only trust node keys signed
  by trusted lock keys, so a compromised coordination server can't add nodes.
  **Resolved by [ADR-0004](0004-root-of-trust-roster-and-enrollment.md):** owner root keys sign a
  hash-chained, append-only roster.

## References

- D. P. Anderson, "BOINC: A System for Public-Resource Computing and Storage", Grid 2004. Application
  code signing with an offline key, so a compromised server can't distribute malware.
- J. Samuel, N. Mathewson, J. Cappos, R. Dingledine, "Survivable Key Compromise in Software Update
  Systems" (TUF), CCS 2010.
- Sigstore (signing and provenance for software artifacts).
- Tailscale, Tailnet Lock.
- CVE-2023-48022 (ShadowRay).
