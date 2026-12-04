# Architecture Decision Records

Each record captures one significant decision: its context, the decision, and its consequences
(format after Michael Nygard, "Documenting Architecture Decisions", 2011). Records are never deleted.
A changed decision gets a new record that marks the old one *Superseded*.

North star: [`../vision.md`](../vision.md). Milestones: [`../roadmap.md`](../roadmap.md).

## Accepted

| ADR | Title |
|---|---|
| [0001](0001-layered-architecture-and-plugin-tiers.md) | Layered architecture: core, job types, runtimes, drivers |
| [0002](0002-workers-do-not-trust-the-coordinator.md) | Workers do not trust the coordinator |
| [0003](0003-starting-workspace-and-crate-split-rules.md) | Starting workspace and rules for splitting crates |
| [0004](0004-root-of-trust-roster-and-enrollment.md) | Root of trust, roster and enrollment |
| [0005](0005-invites-freshness-recovery-and-credential-lifetimes.md) | Invites, roster freshness, recovery and credential lifetimes |
| [0006](0006-network-topology.md) | Network topology |
| [0007](0007-roles-and-authorization.md) | Roles and authorization |
| [0008](0008-resource-and-attribute-vocabulary.md) | Resource and attribute vocabulary |
| [0009](0009-runtime-contract-and-task-execution.md) | Runtime contract and task execution |
| [0010](0010-storage-drivers-and-mvp-data-security.md) | Storage drivers and MVP data security |
| [0011](0011-liveness-and-task-lifecycle.md) | Liveness and task lifecycle |
| [0012](0012-capacity-and-permissions.md) | Capacity and permissions |
| [0013](0013-signed-data-format-and-checking.md) | Signed data: format and checking |
| [0014](0014-task-integrity-and-identity.md) | Task integrity and identity |
| [0015](0015-resource-options.md) | Resource options |
| [0016](0016-tls-identity-and-swappable-security.md) | TLS identity and swappable security |

## Deferred decisions

These are deferred to the M2 Python runtime (see [`../roadmap.md`](../roadmap.md)). The
recommendations below stand but are **not yet confirmed**.

| ID | Topic | Current recommendation |
|---|---|---|
| D8 | Isolation tiers (deferred to M2) | T1 process sandbox (owner's own signed code only), T2 gVisor container, T3 VM with GPU passthrough, T4 confidential computing. The scheduler never places a job below its minimum tier. Designed with the Python runtime (ADR-0009). |
| D11 | Accelerator resolution (deferred to M2) | Per-worker environment resolution. Union of GPU architectures, LCD of toolkit, numeric LCD only when results must agree. `compatible`/`strict` consistency policy. Prebuilt packages only at first; source builds later. Designed with the Python runtime (ADR-0009). |
