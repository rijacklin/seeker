# Seeker

The most secure and easiest way to split work into independent units, run them on idle,
heterogeneous hardware (physical machines, VMs, containers; any GPU vendor or CPU), and collect the
results. "Laravel for distributed computing." It starts on a home LAN and scales to data centers.
Built for coarse-grained work (seconds to minutes per task).

Full vision: [`docs/vision.md`](docs/vision.md). Decisions: [`docs/adr/`](docs/adr/README.md).

## Principles

- **Secure by default and invisible.** Every control has a zero-config default. A compromised
  coordinator cannot run anything a worker's owner didn't authorize (ADR-0002).
- **The golden path is the product:** `seeker init → invite → join → run → ui` in under 5 minutes.
- **One binary, one protocol, at every scale.** Enterprise features are layers, never a fork.
- **Solid core, then layers and plugins.** The core reasons only about resources, requirements and
  trust. Job types and runtimes are plugins; storage backends are compiled-in drivers (ADR-0001).
- **Refuse rather than pretend** when work can't be split, can't fit anywhere, or needs guarantees
  Seeker can't give.

## Workspace (ADR-0003)

| Crate | Role | Rule |
|---|---|---|
| `seeker-core` | Models, state machines, matching, signing, extension traits | Pure: no async, network, filesystem or gRPC |
| `seeker-protocol` | `.proto` + generated gRPC code | Signed manifests stay opaque bytes |
| `seeker` | The single binary: `cli`, `coordinator`, `worker`, `client`, `store` modules | `coordinator` and `worker` never import each other |

Split modules into new crates only on the triggers listed in ADR-0003.

## Working agreements

- Record significant decisions as ADRs in `docs/adr/`. Pending decisions are tracked in its README;
  don't treat them as settled.
- Milestones are in [`docs/roadmap.md`](docs/roadmap.md). M1 proves the core with a built-in
  Mandelbrot job type (CPU, plus GPU via `wgpu`) across the local machines, including disconnecting a
  worker on purpose to confirm its tasks are reassigned.
- Build, check and cross-build instructions: [`docs/development.md`](docs/development.md). Run
  `scripts/check-architecture.sh` before pushing.
