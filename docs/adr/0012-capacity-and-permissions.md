# ADR-0012: Capacity and permissions

- **Status:** Accepted
- **Date:** 2026-12-04

## Context

Workers offer only part of their machine, and how much they can offer changes as the owner uses the
machine. The scheduler must never overcommit a worker. Tasks must also get only the access they
need.

Two different quantities are involved:

- **Offered capacity:** what the machine can give right now. It changes when the owner opens a game,
  so it has to come from the worker.
- **Reserved capacity:** what the coordinator has already promised to running attempts. The
  coordinator knows this exactly, because it made the promises itself.

Precedents: the Kubernetes scheduler places pods based on their declared *requests*, while the
kubelet evicts based on *actual* usage. Borg separates reservations from limits (Verma et al.,
EuroSys 2015).

## Decision

### 1. Free capacity = offered − reserved

Workers report offered capacity in each heartbeat. The coordinator subtracts its own record of what
in-flight attempts have reserved. Live usage reported by the worker is never used for admission,
because it lags behind: two requests arriving between heartbeats would both see the same "free"
capacity and overcommit the worker.

### 2. CPU

- Offer `floor(cores / 2)` cores.
- Run tasks at the **lowest OS priority**: `nice 19` on Linux, `IDLE_PRIORITY_CLASS` on Windows,
  background QoS on macOS. The OS then hands CPU back to the owner immediately, the approach used by
  BOINC and Folding@home.

### 3. Memory

- Offer `0.5 × (available + memory used by Seeker's own tasks)`. Adding Seeker's own usage back
  prevents a feedback loop where Seeker's tasks shrink its own offer.
- **Smoothed:** shrink fast, grow slowly, the same asymmetry as TCP congestion control (Jacobson,
  SIGCOMM 1988).
- **Soft threshold:** the worker stops requesting new tasks. **Hard threshold:** the worker preempts
  its newest attempt (`PREEMPTED`, ADR-0009). Modeled on the kubelet's soft and hard eviction
  thresholds.

### 4. GPU

- **The owner switches each GPU on or off:** `seeker worker gpu on|off`. GPUs are whole devices
  (ADR-0008).
- Automatic idle detection (utilization, VRAM use, apps that are running) is **deferred** to a later
  worker-policy feature.

### 5. Permissions

- Every signed manifest (ADR-0002) has a `permissions` section covering **network, files and GPU**.
- **Deny by default.** Permissions are declared in code (e.g. `@seeker.task(net=[...])`) and **never
  prompted for**, since batch jobs have nobody to answer a prompt.
- Workers **refuse** (outcome `REFUSED`, ADR-0011) any task whose permissions exceed the worker
  owner's policy. This check is active **from M1**, even though the built-in Mandelbrot job requests
  no permissions.
- **Enforcement** (actually blocking network or file access) comes with the T1 process sandbox in M2
  (D8).

## Consequences

**Positive**

- The scheduler never overcommits a worker, and the owner's own use of the machine always wins.
- The permission model is in the protocol and checked from the first release. Sandbox enforcement
  plugs in later without changing the manifest.

**Negative / costs**

- Static CPU and GPU offers leave capacity unused when the owner is away. Automatic idle detection
  will recover it later.
- In M1, permissions are only checked, not enforced. That's acceptable while only built-in job types
  run.

## References

- A. Verma et al., "Large-scale cluster management at Google with Borg", EuroSys 2015.
- V. Jacobson, "Congestion Avoidance and Control", SIGCOMM 1988.
- Kubernetes: scheduling on resource requests; kubelet eviction thresholds.
- D. Anderson, "BOINC: A System for Public-Resource Computing and Storage", Grid 2004.
- Deno's permission model.
