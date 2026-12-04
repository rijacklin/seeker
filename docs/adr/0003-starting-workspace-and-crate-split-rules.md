# ADR-0003: Starting workspace and rules for splitting crates

- **Status:** Accepted. The version rule in section 2 is refined by
  [ADR-0013](0013-signed-data-format-and-checking.md).
- **Date:** 2026-12-04

## Context

The original workspace had five crates: `seeker-cli`, `seeker-coordinator`, `seeker-worker`,
`seeker-core` and `seeker-protocol`. Three of them built separate binaries. Two things argue against
that:

- The vision calls for **one static binary** with roles as subcommands. Precedents: k3s
  (`server`/`agent`), Nomad and Consul (one binary, agent in server or client mode).
- The project must stay manageable. Composability should come from a solid core with layers and
  plugins added as the system grows.

Composability comes from **interfaces** (traits, `.proto` files, later WIT), not from the number of
crates. If the interfaces are clean, crate boundaries are cheap to add later. If they're added too
early, they're expensive to maintain. See Martin Fowler, "MonolithFirst" (2015), and ripgrep, whose
`ignore` and `grep` crates were split out only once they had other consumers.

## Decision

### 1. Start with three crates

| Crate | Contents | Rule |
|---|---|---|
| `seeker-core` | Job/Task/Attempt models, state machines, requirement matching, manifest signing and verification, the extension interfaces (`JobType`, `Runtime`, `Store` traits) | **Pure.** No async runtime, network, filesystem or gRPC dependencies. This is the core layer from ADR-0001. |
| `seeker-protocol` | `.proto` definitions, generated gRPC code, conversions to and from `seeker-core` types | Keeps generated code and the gRPC dependency out of the core. The `.proto` files are the contract future SDKs generate from. |
| `seeker` | The single binary. Modules: `cli`, `coordinator`, `worker`, `client`, `store` (SQLite) | `coordinator` and `worker` never import each other. They share only `seeker-core` and `seeker-protocol`. |

`seeker-cli`, `seeker-coordinator` and `seeker-worker` are merged into `seeker`.

### 2. Right on day one (cheap now, expensive later)

- `seeker-core` stays pure.
- The `JobType`, `Runtime` and `Store` traits exist from the start, even with one implementation
  each.
- Protocol messages carry a version.
- Signed manifests travel as **opaque bytes inside an envelope** and are never re-serialized for
  verification, because protobuf encoding isn't canonical (the DSSE pattern used by Sigstore and
  in-toto).

### 3. Split out later, each on a concrete trigger

| Split out | Trigger |
|---|---|
| `store` module → `seeker-store` with feature flags | A second storage driver (Postgres or BullMQ) |
| `client` module → `seeker-client` | The Python SDK needs it |
| Signing code → `seeker-trust` | The pre-1.0 security audit needs a precise scope |
| `coordinator`, `worker` → library crates | Compile times hurt, or a slim worker-only build is wanted |
| `seeker-jobtype` (wasmtime host) | The first job type that isn't built in |
| Runtime / OS-sandbox crates | The second runtime |

### 4. Consequences for earlier open questions

- **Single binary:** decided. The cost: worker machines also carry coordinator code they never run.
  A feature-gated slim worker build can be added later if that ever matters.
- **Mandelbrot:** a native built-in job type behind the `JobType` trait. The wasmtime host and the
  `wasm32-wasip2` toolchain stay out of the MVP. WebAssembly is one implementation of the trait,
  added when the first non-built-in job type needs it.
- **Python SDK (PyO3 vs pure Python):** deferred until SDK work starts. That is also the trigger for
  splitting out `seeker-client`.

## Consequences

**Positive**

- Fewer moving parts than the original layout (3 crates instead of 5).
- The one boundary that matters most from the start, a pure core, is enforced by the compiler.
- Every future split has a named trigger, not a guess.

**Negative / costs**

- The rule that `coordinator` and `worker` don't import each other is a convention within one
  crate, not something the compiler enforces. Code review, or a simple CI check, has to enforce it
  until the modules are split into crates.
