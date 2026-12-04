# ADR-0008: Resource and attribute vocabulary

- **Status:** Accepted. Extended by [ADR-0015](0015-resource-options.md) (resource options).
- **Date:** 2026-12-04

## Context

Every scheduling decision depends on how tasks describe what they need and how workers describe what
they offer. This vocabulary lives in the core and the protocol, so it's expensive to change.
It has to be precise enough for the scheduler to count what it has reserved, yet extensible enough
that runtimes (plugins, ADR-0001) can add attributes such as `blender.version` without a core
change.

Precedents:

- HTCondor ClassAds (Raman, Livny & Solomon, "Matchmaking: Distributed Resource Management for High
  Throughput Computing", HPDC 1998): fully symmetric expressions. Powerful, but hard to reason about,
  and the scheduler can't count what it has promised.
- Nomad: fingerprinted node attributes (`attr.*`), user metadata (`meta.*`), devices and constraints.
- Kubernetes: well-known labels, extended resources, Dynamic Resource Allocation.

## Decision

### 1. Counted resources: reserved and counted by the scheduler

- CPU cores, memory (in bytes), and **GPU devices**.
- **GPUs are whole devices, never fractions.** A worker offers each GPU completely or not at all, so
  a worker with two GPUs offers 0, 1 or 2. Splitting a GPU (MIG, MPS, time-slicing) is out of scope.
- Each GPU device carries its own attributes (vendor, model, architecture, VRAM, backends).

### 2. Attributes come in three tiers

| Tier | Example | Defined by | Representation |
|---|---|---|---|
| **Well-known** | `os`, `arch`, `gpu.vendor`, `gpu.arch`, `gpu.vram`, `gpu.backends`, `isolation.tiers`, `runtimes` | `seeker-core` and the `.proto` files | **Typed protobuf fields** |
| **Runtime-namespaced** | `blender.version`, `cuda.driver` | The runtime that sets them, via `detect()` (ADR-0009) | Typed key/value map. Keys look like `<runtime>.<name>` |
| **Owner labels** | `label.site = basement` | The worker owner, in worker policy | Same map, `label.` prefix |

Names without a prefix, and the `seeker.` prefix, are reserved for the core.

### 3. Adding new attributes

- **Well-known fields only ever grow.** A new one is a new protobuf field number. Fields are never
  renumbered or reused; removed fields are marked `reserved`. A worker built before a field existed
  simply doesn't send it.
- **Runtime-namespaced and owner attributes need no core change.** Runtimes and owners add keys
  freely within their own prefix.
- **Promotion:** when a namespaced attribute turns out to be useful across runtimes, it's promoted to
  a well-known typed field. The old key is still sent as an alias for one deprecation window.
  Precedent: Kubernetes promoted `failure-domain.beta.kubernetes.io/zone` to
  `topology.kubernetes.io/zone` the same way.

### 4. Typed values

Values are one of: string, integer (in base units: bytes, counts), boolean, **version** (compared as
semantic versions, so that `"10" > "9"`), or a list of strings.

### 5. A deliberately small constraint language

- Operators: `=`, `!=`, `in`, `>=`, `<=`, `exists`.
- Constraints are combined with AND; OR is expressed with `in`. No arbitrary expressions.
- **Fail closed:** a constraint on an attribute the worker doesn't report never matches.
  `seeker run --plan` explains why, e.g. "no worker reports `cuda.driver`". This applies principle 8,
  "refuse rather than pretend".

### 6. Trust in worker claims

- **In the MVP, Seeker trusts what workers claim about themselves.** A false hardware claim only
  causes tasks to fail.
- An isolation tier counts only when the **worker owner's policy** states it (ADR-0002), because a
  false tier claim could put another tenant's code on weak isolation.
- **Future:** remote attestation (TPM measured boot, e.g. the Keylime project) for data-center tiers.

## Consequences

**Positive**

- The scheduler can reserve and count resources exactly, while runtimes extend the vocabulary
  freely.
- Old and new workers coexist safely: a missing attribute means "unknown", and constraints on it
  fail closed.

**Negative / costs**

- Two concepts to learn (counted resources vs attributes), plus three attribute tiers.
- Promotion requires a deprecation window and aliasing.
- Trusting worker claims is acceptable only while all workers share a trust domain. Cross-namespace
  sharing (ADR-0007) and data-center tiers will need attestation.
