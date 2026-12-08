# ADR-0001: Layered architecture: core, job types, runtimes, drivers

- **Status:** Accepted
- **Date:** 2026-12-04

## Context

Seeker's goal is to make it easy and safe to delegate divisible work (e.g. 1,000 frames to render,
a dataset to embed) to heterogeneous hardware and collect the results.

Early design discussion kept running into hardware-specific details: CUDA architectures, `nvcc`
toolkit versions, PyTorch builds per GPU. Those details belong to the *application*, not the
orchestrator. Applications such as Blender (CUDA, OptiX, HIP, Metal, CPU) and PyTorch (multiple
backends) already hide the hardware. An orchestrator that stays out of application concerns inherits
that portability for free. An orchestrator that knows about applications has to re-solve it for every
one of them.

Precedents for application-specific plugins over a generic scheduler:

- Blender Flamenco job types (scripts that turn a job into tasks)
- AWS Thinkbox Deadline application plugins
- Nomad task drivers and Terraform providers (out-of-process plugins via HashiCorp `go-plugin`)
- Laravel's first-party packages and drivers

## Decision

### 1. Five layers

| Layer | Owns | Example |
|---|---|---|
| **Job** | What the user wants | "Render frames 1–1000 of `scene.blend` at 1080p" |
| **Job type** (plugin) | How to split, what each piece needs, how to merge | Blender job type: one task per frame, needs GPU or CPU, output is an image sequence |
| **Task** | One unit of work: input hashes, parameters, requirements | Frame 417 |
| **Runtime** (plugin) | How a task runs on *this* machine | Blender with OptiX on an RTX 2060, CUDA on a GTX 1080, CPU fallback on any machine |
| **Worker** | Hardware, availability, owner policy | "GPU offered only when idle; my own namespace only" |

The **core** owns jobs, tasks, workers, scheduling and trust. It reasons only about **resources,
requirements and trust**, never about the meaning of the application.

### 2. Three kinds of extension, each with its own trust model

| | Job types | Runtimes | Drivers |
|---|---|---|---|
| Purpose | Split / declare requirements / merge | Run tasks on hardware | Store, queue, blob storage |
| Runs on | Client (MVP); coordinator later | Worker | Coordinator |
| Mechanism | **WebAssembly components**: pure functions, data in, data out, no ambient capabilities; interface defined in versioned WIT | Native, signed | Compiled into the binary as Rust features; never loaded at runtime |
| Can harm | Correctness of *that job's* task graph | The worker's host | The coordinator |

- **Job types run on the client for the MVP.** The CLI/SDK runs the job type and submits the
  resulting tasks, so the coordinator never runs plugin code. Because job types are WebAssembly
  components, the same component can later move to the coordinator for dynamic jobs (e.g.
  low-communication training rounds that re-split based on earlier results) without a rewrite.
- **Drivers stay compiled in**, which keeps the single static binary and avoids loading code at
  runtime into the most sensitive process.

### 3. Trust tiers: first-party by default, community by explicit opt-in

- **First-party plugins** are signed with Seeker's release key and carry Seeker's full security
  guarantees.
- **Community plugins** let users *knowingly* trade away some of those guarantees. Any such trade must
  be:
  1. **Explicit:** never on by default. For example `--allow-community`, or an entry in a policy file.
  2. **Consented to by whoever bears the risk.** For community *job types*, that's the submitter,
     because the risk is the correctness of their own job. For community *runtimes*, it's the
     **worker owner**, through worker-local policy ([ADR-0002](0002-workers-do-not-trust-the-coordinator.md)).
     A submitter can never lower the security of someone else's machine.
  3. **Visible:** the job plan, CLI output and `seeker ui` show the trust tier of every plugin a job
     uses. A `seeker run --plan` preview (in the spirit of `terraform plan`) shows the tasks,
     permissions and plugins before anything is submitted.
  4. **Bounded:** a community job type can't grant its tasks more permissions than the submitter
     granted the job.
  5. **Audited:** recorded in the audit log.
- **First-party only until 1.0.** The plugin interfaces are versioned from day one, but the public
  plugin SDK and registry ship at 1.0, once the interfaces have stopped changing. After 1.0, community
  plugins require signed releases with provenance (e.g. Sigstore) and capability manifests that deny
  by default.

## Consequences

**Positive**

- Seeker stays hardware-agnostic by inheriting the portability of applications and runtimes.
- Job types are small (a Blender job type is a few hundred lines) and safe to accept from the
  community after 1.0.
- A clear question for every future decision: *which layer owns this?*

**Negative / costs**

- Runtimes are the expensive layer: environment setup, GPU detection and OS sandboxing on each
  platform. Keep the number of runtimes small.
- A WebAssembly host (e.g. wasmtime) adds size to the CLI and coordinator.
- Versioned plugin and protocol interfaces need compatibility rules from day one, because old workers
  will coexist with new coordinators.

**Known limits of the model** (Seeker refuses or warns rather than pretending):

1. Work must split into independent units (Amdahl, 1967).
2. Each unit must be runnable on some available runtime and hardware.
3. Computation should outweigh data movement. Content-addressed caching on workers reduces the cost.
4. A unit must fit on at least one machine (e.g. its VRAM requirement).
5. Different hardware can produce results that differ in the last bits. Jobs can pin a hardware class
   when results must match exactly.
6. Trust in plugins, inputs and machines is governed by this ADR and ADR-0002.

## Initial first-party set (proposed, not yet decided)

- Generic `map` over user code (Python SDK first)
- Blender rendering job type and runtime (any GPU vendor, CPU fallback)
- ML batch inference
- Built-in Mandelbrot task (CPU smoke test)

## References

- Blender Flamenco: job types. AWS Thinkbox Deadline: application plugins.
- HashiCorp `go-plugin`; Nomad task drivers; Terraform providers.
- WebAssembly component model and WIT (Bytecode Alliance). Production plugin hosts: Zed editor
  extensions, Envoy proxy-wasm, Shopify Functions.
- G. Amdahl, "Validity of the single processor approach to achieving large scale computing
  capabilities", AFIPS 1967.
