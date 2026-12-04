# Architecture Decision Records

Each record captures one significant decision: its context, the decision, and its consequences
(format after Michael Nygard, "Documenting Architecture Decisions", 2011). Records are never deleted.
A changed decision gets a new record that marks the old one *Superseded*.

North star: [`../vision.md`](../vision.md).

## Accepted

| ADR | Title |
|---|---|
| [0001](0001-layered-architecture-and-plugin-tiers.md) | Layered architecture: core, job types, runtimes, drivers |
| [0002](0002-workers-do-not-trust-the-coordinator.md) | Workers do not trust the coordinator |
| [0003](0003-starting-workspace-and-crate-split-rules.md) | Starting workspace and rules for splitting crates |

## Pending decisions (from the architecture grilling)

Recommendations have been made for each of these but **not yet confirmed**.

| ID | Topic | Current recommendation |
|---|---|---|
| D3 | Network topology | Workers and clients only connect outbound. Self-hosted for now; nothing in the protocol assumes a LAN, so a hosted control plane remains possible. |
| D4 | Enrollment | Swarm-style join token (coordinator URL, CA fingerprint, single-use secret, role, namespace, expiry ≤ 24h). 24-hour certificates that renew automatically. Single-use 1-hour invites by default. Includes the trusted-key question from ADR-0002. |
| D5 | Tenancy and roles | Fixed roles (`owner`, `member`, `worker`) behind a single `authorize(principal, action, resource)` function. Invited members supported in the MVP. |
| D6 | Storage drivers | Driver interface made of domain operations (`claim_task`, `renew_leases`, `complete`), not queue operations. SQLite by default; Postgres and BullMQ/Redis for scale-out. |
| D7 | ML workload class | Independent GPU batch jobs in the MVP; low-communication training (DiLoCo-style) as the v2 flagship; synchronous DDP only in a data-center tier. |
| D8 | Isolation tiers | T1 process sandbox (owner's own signed code only), T2 gVisor container, T3 VM with GPU passthrough, T4 confidential computing. The scheduler never places a job below its minimum tier. |
| D9 | GPU model | GPUs are exclusive and offered only when idle. Preemption is a normal outcome (`PREEMPTED`), with a grace period and a checkpoint hook. |
| D10 | Data movement | Content-addressed artifacts with a hash-keyed cache on each worker; coordinator serves blobs in the MVP. |
| D11 | Accelerator resolution | Per-worker environment resolution. Union of GPU architectures, LCD of toolkit, numeric LCD only when results must agree. `compatible`/`strict` consistency policy. Prebuilt packages only in the MVP; source builds in v2. |
| — | Liveness and state | Unary RPCs, 10s heartbeat / 30s lease / 15s SUSPECT. Fencing tokens plus reconcile on reconnect. Separate Task and Attempt state machines with failure (3) and lost (5) budgets. |
| — | Capacity | Offered capacity from heartbeats minus the coordinator's reservations. Memory offer = 0.5 × (available + seeker_resident), smoothed. CPU at lowest OS priority. |
| — | Permissions | Deny by default, declared in code, never prompted. |
| — | Encryption at rest | Per-namespace encryption of result blobs from day one. |
