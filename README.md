# <b>Seeker</b>
[![Rust requirement][rust-requirement]](https://www.rust-lang.org/tools/install)
[![Status][status]](docs/roadmap.md)

| Package     | Seeker                                                          |
| ----------- | -----------                                                     |
| Build       | [![CI](https://github.com/rijacklin/seeker/actions/workflows/ci.yml/badge.svg)](https://github.com/rijacklin/seeker/actions/workflows/ci.yml) |
| Source      | https://github.com/rijacklin/seeker                             |
| Stack       | Rust, gRPC (tonic, prost), rustls with aws-lc-rs, SQLite, wgpu  |
| Platforms   | Linux, Windows, macOS; Vulkan, DX12 and Metal GPUs, or CPU only |
| Keywords    | distributed computing, idle compute, GPU, scheduling, mTLS, signed manifests, homelab |

[rust-requirement]: https://img.shields.io/badge/Rust-1.98-B7410E
[status]: https://img.shields.io/badge/status-M1%20in%20progress-orange

Seeker splits work into independent units, runs them on idle machines you already own, and collects the results.

<br/>

___________

## Highlights

- **Workers don't trust the coordinator:** Jobs are signed by the person who submits them, and each worker checks the signature and every input hash before running anything. A compromised coordinator can delay work, but can't run anything a machine's owner didn't allow.
- **Secure by default, with nothing to configure:** Mutual TLS between every machine, keys checked against a signed, append-only roster, and post-quantum key exchange by default.
- **Any hardware:** NVIDIA, AMD, and Apple GPUs through `wgpu` (Vulkan, DX12, Metal), with no CUDA, plus a CPU path on every machine.
- **Built for coarse-grained work:** Tasks that take seconds to minutes, such as rendering frames or batch ML jobs.
- **One binary, three roles:** The same `seeker` executable is the coordinator, the worker, and the client. Storage is embedded SQLite by default.
- **Architecture rules enforced in CI:** The core crate stays pure (no I/O, async or clock), and the coordinator and worker never import each other. CI pipeline builds, tests, and runs the binary on three major platforms (Linux, Windows, and macOS).

## Architecture

```mermaid
flowchart LR
    owner([Owner device]) -- "signs roster" --> coord
    client([Client]) -- "signed job" --> coord[Coordinator]
    subgraph workers [Idle machines]
        w1[Worker: GPU]
        w2[Worker: GPU]
        w3[Worker: CPU]
    end
    coord -- "mTLS: routes tasks" --> w1
    coord -- "mTLS" --> w2
    coord -- "mTLS" --> w3
    w1 -. "signed results" .-> coord
    coord -. results .-> client
```

The coordinator only schedules. Workers verify each job against the owner-signed roster of clients, enforce their owner's local policy, and run each task in its own process.

## Status

Seeker is very early stage. Currently, the core of the system is being tested by rendering a Mandelbrot set as a job, spread across three devices. This testing includes disconnecting a worker mid-job to confirm its tasks are reassigned. See the [roadmap](docs/roadmap.md).

## Documentation

| Doc | What's in it |
| --- | ------------ |
| [Vision](docs/vision.md) | What Seeker is for, who it's for, and the principles behind it |
| [Roadmap](docs/roadmap.md) | Milestones, from M1 through 1.0 |
| [M1 plan](docs/m1-plan.md) | How the first milestone is being built, and the gRPC API |
| [Architecture decisions](docs/adr/README.md) | The context, decision and consequences behind each major choice |
| [Development](docs/development.md) | Building, checking and cross-building for each OS |

## Quick start

Install [rustup](https://rustup.rs) (it picks up the pinned toolchain), then run:

```bash
cargo run --release --package seeker -- dev gpus
cargo run --release --package seeker -- dev mandelbrot
```

This lists the GPUs Seeker can see, then renders the Mandelbrot set on the CPU and the best GPU and writes `mandelbrot-cpu.png` and `mandelbrot-gpu.png`. See [Development](docs/development.md) for the tests and other targets.
