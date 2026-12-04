# Seeker Roadmap

Milestones, in order. Each one ends with something that runs. See [`vision.md`](vision.md) and the
[ADRs](adr/README.md).

## M1: Prove the core

Plan: [`m1-plan.md`](m1-plan.md). Planning inputs (fleet, development setup, Mandelbrot details,
protocol operations): [`m1-inputs.md`](m1-inputs.md).

- The golden path: `seeker coordinator up` → `seeker init --claim` → `seeker invite` → `seeker join`
  → `seeker run`.
- Coordinator, worker and client, with mTLS, the signed roster, and signed manifests and results.
- **Built-in Mandelbrot job type** across all four local machines:
  - **CPU** (f64), plus **GPU via `wgpu`**: Vulkan/DX12 on the GTX 1080 and RTX 2060, Metal on the
    Radeon 5300M, and the CPU on the i5. No CUDA and no Python.
- What M1 proves:
  - task and worker matching (ADR-0008)
  - exclusive GPUs
  - preemption
  - every task in its own process (ADR-0009)
  - pinning a job to one hardware class, since GPU shaders use f32 and the CPU uses f64
- **Fault-tolerance test:** disconnect a worker during a job. Its unfinished tasks are reassigned.

## M2: First real runtime, Python ML batch

- For the first target user: GPUs in several machines, running ML work.
- Python runtime with the T1 process sandbox (D8).
- Environments resolved per worker, using prebuilt packages only (D11).
- Python SDK with `map`. Split out the `seeker-client` crate (ADR-0003).

## M3: Blender runtime and job type

- Rendering on any GPU vendor, with CPU fallback. Always run with `--disable-autoexec`, because
  `.blend` files can embed Python that runs automatically.

## Later (unordered)

- Low-communication training in rounds (DiLoCo-style) as the v2 flagship. Needs task dependencies.
- WebAssembly job types. Community plugins after 1.0 (ADR-0001).
- OCI + gVisor runtime (T2), and VMs with GPU passthrough (T3) for data centers.
- A relay for remote workers and mobile approvals (ADR-0006). Mobile app as a root device
  (ADR-0004).
- Sharing workers across namespaces (ADR-0007). Remote attestation (ADR-0008).

## Before 1.0

- Close the MVP exception on data at rest (ADR-0010): encryption at rest and result confidentiality.
- Signed, reproducible releases and a published threat model.
- An external security audit.
